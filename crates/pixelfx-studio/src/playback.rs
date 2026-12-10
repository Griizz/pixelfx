//! The playback state machine of the preview: which frame is showing, as a function of elapsed time. No window, no
//! clock; the caller passes the time that passed. Mirrors the gallery's `tick` (`gallery/app.js`): time accumulates
//! (capped, so a stall does not fast-forward), a frame is consumed per `1 / fps`, a loop wraps, a one-shot holds its
//! last frame and starts over after [`REST`].

/// How long a one-shot holds its last frame before it restarts (the gallery's 0.45 s).
pub const REST: f64 = 0.45;
/// The most time one `advance` takes in (the gallery's cap): a long stall plays on, it does not skip ahead.
const MAX_ACC: f64 = 0.25;
/// The speeds the preview offers.
pub const SPEEDS: [f64; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];

/// The frame count of a clip: `max(1, round(duration * fps) + (loop ? 0 : 1))` (`render::frame_count`).
pub fn frame_count(duration: f64, fps: f64, looping: bool) -> usize {
    ((duration * fps).round() + if looping { 0.0 } else { 1.0 }).max(1.0) as usize
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playback {
    frames: usize,
    fps: f64,
    looping: bool,
    pub playing: bool,
    pub speed: f64,
    /// Off: play to the last frame and stay there, whatever the clip's own kind (a loop wraps, a one-shot restarts
    /// after [`REST`], only with this on).
    pub repeat: bool,
    frame: usize,
    /// Time not yet turned into frames.
    acc: f64,
    /// How long a one-shot has held its last frame.
    wait: f64,
}

impl Playback {
    pub fn new(frames: usize, fps: f64, looping: bool) -> Playback {
        Playback { frames: frames.max(1), fps: fps.max(1e-3), looping, playing: true, speed: 1.0, repeat: true, frame: 0, acc: 0.0, wait: 0.0 }
    }

    pub fn frame(&self) -> usize {
        self.frame
    }
    pub fn frames(&self) -> usize {
        self.frames
    }
    pub fn fps(&self) -> f64 {
        self.fps
    }
    pub fn looping(&self) -> bool {
        self.looping
    }
    /// The playhead in seconds.
    pub fn time(&self) -> f64 {
        self.frame as f64 / self.fps
    }

    /// A new clip (the effect was rebuilt or its options changed): keep the frame when it still exists.
    pub fn set_clip(&mut self, frames: usize, fps: f64, looping: bool) {
        self.frames = frames.max(1);
        self.fps = fps.max(1e-3);
        self.looping = looping;
        self.frame = self.frame.min(self.frames - 1);
    }

    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
        self.wait = 0.0;
    }

    /// Play from the first frame.
    pub fn restart(&mut self) {
        self.frame = 0;
        self.acc = 0.0;
        self.wait = 0.0;
    }

    /// Take `dt` seconds in. Returns whether the frame changed.
    pub fn advance(&mut self, dt: f64) -> bool {
        if !self.playing || dt <= 0.0 {
            return false;
        }
        let before = self.frame;
        let step = 1.0 / self.fps;
        self.acc = (self.acc + dt * self.speed).min(MAX_ACC);
        while self.acc >= step {
            self.acc -= step;
            if self.frame + 1 < self.frames {
                self.frame += 1;
            } else if !self.repeat {
                self.acc = 0.0;
                break;
            } else if self.looping {
                self.frame = 0;
            } else {
                self.wait += step;
                if self.wait > REST {
                    self.restart();
                }
            }
        }
        self.frame != before
    }

    /// Move the playhead by `delta` frames, wrapping both ways. Playback is the caller's to pause.
    pub fn step(&mut self, delta: i64) {
        self.frame = (self.frame as i64 + delta).rem_euclid(self.frames as i64) as usize;
        self.acc = 0.0;
        self.wait = 0.0;
    }

    /// Put the playhead on `frame`, clamped to the clip.
    pub fn scrub(&mut self, frame: usize) {
        self.frame = frame.min(self.frames - 1);
        self.acc = 0.0;
        self.wait = 0.0;
    }

    /// Put the playhead on the fraction `x` (0..=1) of the clip: the timeline's pointer position.
    pub fn scrub_to(&mut self, x: f64) {
        let x = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        self.scrub((x * (self.frames - 1) as f64).round() as usize);
    }
}

/// The order to ask a draw-only effect for its frames: the playhead first, then outward (`+1`, `-1`, `+2`, ...), so
/// what the author is looking at arrives first.
pub fn outward_order(playhead: usize, frames: usize) -> Vec<usize> {
    let p = playhead.min(frames.saturating_sub(1));
    let mut v = Vec::with_capacity(frames);
    if frames == 0 {
        return v;
    }
    v.push(p);
    for d in 1..frames {
        if p + d < frames {
            v.push(p + d);
        }
        if d <= p {
            v.push(p - d);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_count_follows_the_engine() {
        assert_eq!(frame_count(1.0, 30.0, true), 30);
        assert_eq!(frame_count(1.0, 30.0, false), 31);
        assert_eq!(frame_count(0.0, 30.0, true), 1);
        assert_eq!(frame_count(0.5, 15.0, false), 9); // round(7.5) = 8, plus the last frame
    }

    #[test]
    fn time_becomes_whole_frames_and_the_rest_carries_over() {
        let mut p = Playback::new(10, 10.0, true);
        assert!(!p.advance(0.05));
        assert_eq!(p.frame(), 0);
        assert!(p.advance(0.05)); // 0.1 s in total
        assert_eq!(p.frame(), 1);
        assert!(p.advance(0.2));
        assert_eq!(p.frame(), 3);
    }

    #[test]
    fn a_loop_wraps() {
        let mut p = Playback::new(4, 10.0, true);
        p.scrub(3);
        p.advance(0.1);
        assert_eq!(p.frame(), 0);
        p.advance(0.25);
        assert_eq!(p.frame(), 2);
    }

    #[test]
    fn a_one_shot_holds_its_last_frame_then_restarts_after_the_rest() {
        let mut p = Playback::new(3, 10.0, false);
        p.advance(0.2);
        assert_eq!(p.frame(), 2);
        // 0.4 s of rest: still held (the rest must exceed 0.45 s)
        for _ in 0..4 {
            p.advance(0.1);
            assert_eq!(p.frame(), 2);
        }
        p.advance(0.1); // the fifth step of rest passes 0.45
        assert_eq!(p.frame(), 0);
        p.advance(0.1);
        assert_eq!(p.frame(), 1);
    }

    #[test]
    fn without_repeat_both_kinds_stop_on_the_last_frame() {
        for looping in [true, false] {
            let mut p = Playback::new(3, 10.0, looping);
            p.repeat = false;
            p.advance(0.2);
            assert_eq!(p.frame(), 2);
            for _ in 0..20 {
                p.advance(0.1);
            }
            assert_eq!(p.frame(), 2, "looping: {looping}");
            p.restart();
            p.advance(0.1);
            assert_eq!(p.frame(), 1);
        }
    }

    #[test]
    fn speed_scales_time() {
        // 8 fps: a frame is 0.125 s, exact in binary
        let mut p = Playback::new(100, 8.0, true);
        p.speed = 0.5;
        p.advance(0.25);
        assert_eq!(p.frame(), 1);
        let mut q = Playback::new(100, 8.0, true);
        q.speed = 4.0;
        q.advance(0.0625);
        assert_eq!(q.frame(), 2);
    }

    #[test]
    fn a_stall_does_not_skip_ahead() {
        let mut p = Playback::new(1000, 8.0, true);
        p.advance(5.0);
        assert_eq!(p.frame(), 2); // 0.25 s of frames at most
    }

    #[test]
    fn paused_time_does_not_pass() {
        let mut p = Playback::new(10, 10.0, true);
        p.playing = false;
        assert!(!p.advance(1.0));
        assert_eq!(p.frame(), 0);
        p.playing = true;
        p.advance(0.1);
        assert_eq!(p.frame(), 1);
    }

    #[test]
    fn stepping_wraps_both_ways() {
        let mut p = Playback::new(5, 10.0, false);
        p.step(-1);
        assert_eq!(p.frame(), 4);
        p.step(1);
        assert_eq!(p.frame(), 0);
        p.step(7);
        assert_eq!(p.frame(), 2);
        p.step(-12);
        assert_eq!(p.frame(), 0);
    }

    #[test]
    fn scrubbing_clamps_and_drops_leftover_time() {
        let mut p = Playback::new(5, 10.0, true);
        p.advance(0.05);
        p.scrub(99);
        assert_eq!(p.frame(), 4);
        p.scrub(1);
        p.advance(0.05); // the 0.05 s from before must not count
        assert_eq!(p.frame(), 1);
        p.scrub_to(1.0);
        assert_eq!(p.frame(), 4);
        p.scrub_to(-3.0);
        assert_eq!(p.frame(), 0);
        p.scrub_to(0.5);
        assert_eq!(p.frame(), 2);
        p.scrub_to(f64::NAN);
        assert_eq!(p.frame(), 0);
    }

    #[test]
    fn a_shorter_clip_keeps_the_playhead_inside() {
        let mut p = Playback::new(20, 10.0, true);
        p.scrub(15);
        p.set_clip(8, 10.0, true);
        assert_eq!(p.frame(), 7);
        p.set_clip(40, 20.0, false);
        assert_eq!((p.frame(), p.frames(), p.looping()), (7, 40, false));
    }

    #[test]
    fn a_single_frame_clip_is_stable() {
        let mut p = Playback::new(1, 10.0, true);
        p.advance(0.3);
        p.step(1);
        p.scrub(5);
        assert_eq!(p.frame(), 0);
    }

    #[test]
    fn outward_order_starts_at_the_playhead_and_covers_every_frame_once() {
        assert_eq!(outward_order(2, 6), [2, 3, 1, 4, 0, 5]);
        assert_eq!(outward_order(0, 3), [0, 1, 2]);
        assert_eq!(outward_order(9, 3), [2, 1, 0]);
        assert_eq!(outward_order(0, 0), Vec::<usize>::new());
        for p in 0..7 {
            let mut v = outward_order(p, 7);
            v.sort_unstable();
            assert_eq!(v, (0..7).collect::<Vec<_>>());
        }
    }
}
