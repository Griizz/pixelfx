//! The session and the preview state together, without a window: what the front end does, minus drawing.

mod common;

use common::*;
use pixelfx_studio::protocol::Plane;
use pixelfx_studio::scan::EffectEntry;
use pixelfx_studio::session::{Request, Session};
use pixelfx_studio::state::{Banner, PreviewState};
use serde_json::json;
use std::time::{Duration, Instant};

/// Feed updates into `state` (starting any render it asks for) until `until` holds.
fn pump(session: &Session, state: &mut PreviewState, until: impl Fn(&PreviewState) -> bool) {
    let end = Instant::now() + Duration::from_secs(120);
    while !until(state) {
        assert!(Instant::now() < end, "timed out; banner {:?}", state.banner);
        if let Some(u) = session.recv_timeout(Duration::from_millis(50)) {
            if let Some(r) = state.apply(u) {
                session.send(Request::Render(r));
            }
        }
    }
}

fn open(session: &Session, state: &mut PreviewState, e: &EffectEntry) {
    state.open(&e.id);
    session.send(Request::Open(e.clone()));
}

#[test]
fn opening_an_effect_builds_it_and_fills_the_preview() {
    if !have_cargo() {
        return;
    }
    let session = Session::start(repo());
    let mut state = PreviewState::default();
    open(&session, &mut state, &fixture("fx_draw"));
    pump(&session, &mut state, |s| s.ready.is_some() && !s.is_rendering());
    assert_eq!((state.playback.frames(), state.banner.clone()), (6, None));
    assert_eq!(state.planes(), [Plane::Composite, Plane::Base, Plane::Light]);
    let shown = state.shown().expect("the frame at the playhead");
    assert_eq!((shown.plane.plane, shown.plane.w, shown.plane.h, shown.previous), (Plane::Composite, 32, 24, false));

    // a view change renders the layer; the layer plane has transparent pixels, the dark composite has none
    let r = state.set_plane(Plane::Base).unwrap();
    session.send(Request::Render(r));
    pump(&session, &mut state, |s| !s.is_rendering());
    let layer = state.shown().unwrap().plane;
    assert_eq!(layer.plane, Plane::Base);
    assert!(layer.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0));

    // the seed re-renders with the same frame count
    let r = state.set_seed(42).unwrap();
    assert_eq!(r.seed, Some(42.0));
    session.send(Request::Render(r));
    pump(&session, &mut state, |s| !s.is_rendering());
    assert_eq!((state.playback.frames(), state.banner.clone()), (6, None));
}

#[test]
fn a_panic_is_a_banner_with_the_original_location_and_the_preview_recovers() {
    if !have_cargo() {
        return;
    }
    let session = Session::start(repo());
    let mut state = PreviewState::default();
    open(&session, &mut state, &fixture("fx_draw"));
    pump(&session, &mut state, |s| s.ready.is_some() && !s.is_rendering());

    session.send(Request::Opts(json!({"boom": 1})));
    let r = state.render_request().unwrap();
    session.send(Request::Render(r));
    pump(&session, &mut state, |s| s.banner.is_some());
    let Some(Banner::Panic { message, location }) = state.banner.clone() else { panic!("{:?}", state.banner) };
    assert!(message.contains("index out of bounds"), "{message}");
    assert!(location.unwrap().contains("fx_draw.rs:"), "the location is in the original file");

    // fixing the options renders again on the same runner
    session.send(Request::Opts(json!({"boom": 0})));
    let r = state.render_request().unwrap();
    session.send(Request::Render(r));
    pump(&session, &mut state, |s| s.banner.is_none() && !s.is_rendering());
    assert!(state.shown().is_some());
}

#[test]
fn a_file_that_does_not_compile_is_a_build_banner_and_opening_another_effect_replaces_it() {
    if !have_cargo() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("pixelfx-studio-session-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let broken = dir.join("broken.rs");
    let good = std::fs::read_to_string(fixture("fx_draw").path).unwrap();
    std::fs::write(&broken, good.replace("p.disc(", "let _x: u8 = true;\n    p.disc(")).unwrap();
    let entry = EffectEntry { id: "fixtures/session-broken".into(), path: broken, lib_path: None };

    let session = Session::start(repo());
    let mut state = PreviewState::default();
    open(&session, &mut state, &entry);
    pump(&session, &mut state, |s| matches!(s.banner, Some(Banner::BuildFailed { .. })));
    let Some(Banner::BuildFailed { errors }) = state.banner.clone() else { unreachable!() };
    assert!(errors[0].message.contains("mismatched types"), "{errors:?}");
    assert_eq!(errors[0].line, 32, "the line is the original file's");
    assert!(state.ready.is_none() && state.render_request().is_none());

    open(&session, &mut state, &fixture("fx_draw"));
    pump(&session, &mut state, |s| s.ready.is_some() && !s.is_rendering());
    assert_eq!(state.banner, None);
    std::fs::remove_dir_all(dir).unwrap();
}
