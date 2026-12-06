use std::sync::Arc;
use std::time::Duration;

use pixelfx_baker::{Job, Lane, Popped, TwoLaneQueue};

fn job(key: &'static str, next_frame: usize) -> Job<&'static str> {
    Job { key, next_frame }
}

fn drain(q: &TwoLaneQueue<&'static str>) -> Vec<(&'static str, usize)> {
    std::iter::from_fn(|| q.try_pop()).map(|j| (j.key, j.next_frame)).collect()
}

#[test]
fn playing_lane_goes_before_later_lane() {
    let q = TwoLaneQueue::new();
    q.push_later(job("a", 0));
    q.push_later(job("b", 0));
    q.mark_playing(&"b");
    assert_eq!(drain(&q), [("b", 0), ("a", 0)]);
}

#[test]
fn each_lane_keeps_its_order() {
    let q = TwoLaneQueue::new();
    for k in ["a", "b", "c", "d"] {
        q.push_later(job(k, 0));
    }
    q.mark_playing(&"c");
    q.mark_playing(&"a");
    assert_eq!(drain(&q), [("c", 0), ("a", 0), ("b", 0), ("d", 0)]);
}

#[test]
fn a_requested_bake_of_a_playing_key_joins_the_playing_lane() {
    let q = TwoLaneQueue::new();
    q.push_later(job("a", 0));
    q.mark_playing(&"b");
    q.push_later(job("b", 0));
    assert_eq!(drain(&q), [("b", 0), ("a", 0)]);
}

#[test]
fn a_held_bake_marked_playing_joins_the_playing_lane_when_requeued() {
    let q = TwoLaneQueue::new();
    q.push_later(job("a", 0));
    q.push_later(job("b", 0));
    let held = q.try_pop().unwrap();
    assert_eq!(held.key, "a");
    q.mark_playing(&"a");
    q.requeue_front(Job { next_frame: 3, ..held }, Lane::Later);
    assert!(q.playing_waiting());
    assert_eq!(drain(&q), [("a", 3), ("b", 0)]);
}

#[test]
fn a_yielding_bake_goes_back_to_the_front_of_its_lane() {
    let q = TwoLaneQueue::new();
    for k in ["a", "b", "c"] {
        q.push_later(job(k, 0));
    }
    let held = q.try_pop().unwrap();
    q.mark_playing(&"c");
    q.requeue_front(Job { next_frame: 5, ..held }, Lane::Later);
    assert_eq!(drain(&q), [("c", 0), ("a", 5), ("b", 0)]);
}

#[test]
fn cancel_removes_every_job_of_the_key() {
    let q = TwoLaneQueue::new();
    q.push_later(job("a", 0));
    q.push_later(job("b", 0));
    q.push_later(job("a", 8));
    q.mark_playing(&"a");
    q.cancel(&"a");
    assert!(!q.playing_waiting());
    assert_eq!(q.len(), 1);
    // A cancelled key no longer counts as playing.
    q.push_later(job("a", 0));
    assert!(!q.playing_waiting());
    assert_eq!(drain(&q), [("b", 0), ("a", 0)]);
}

#[test]
fn playing_waiting_flips_with_the_playing_lane() {
    let q = TwoLaneQueue::new();
    assert!(!q.playing_waiting());
    q.push_later(job("a", 0));
    assert!(!q.playing_waiting());
    q.mark_playing(&"a");
    assert!(q.playing_waiting());
    let held = q.try_pop().unwrap();
    assert!(!q.playing_waiting());
    q.requeue_front(held, Lane::Playing);
    assert!(q.playing_waiting());
}

#[test]
fn shutdown_wakes_a_blocked_worker() {
    let q = Arc::new(TwoLaneQueue::<&'static str>::new());
    let worker = {
        let q = Arc::clone(&q);
        std::thread::spawn(move || q.pop(Duration::from_secs(30)))
    };
    std::thread::sleep(Duration::from_millis(20));
    q.shutdown();
    assert_eq!(worker.join().unwrap(), Popped::Shutdown);
    q.push_later(job("a", 0));
    assert_eq!(q.try_pop(), None);
}

#[test]
fn a_blocked_worker_takes_a_pushed_job() {
    let q = Arc::new(TwoLaneQueue::new());
    let worker = {
        let q = Arc::clone(&q);
        std::thread::spawn(move || q.pop(Duration::from_secs(30)))
    };
    // let the worker block in `pop` first
    std::thread::sleep(Duration::from_millis(50));
    q.push_later(job("a", 2));
    assert_eq!(worker.join().unwrap(), Popped::Job(job("a", 2)));
}

#[test]
fn an_idle_worker_gets_control_back_after_the_timeout() {
    let q = TwoLaneQueue::<&'static str>::new();
    assert_eq!(q.pop(Duration::from_millis(5)), Popped::Idle);
}
