//! The two-lane bake queue: bakes someone plays go first, the rest wait in request order.

use std::collections::{HashSet, VecDeque};
use std::hash::Hash;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// One bake waiting for a worker: its key and the next sheet frame to paint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job<K> {
    pub key: K,
    pub next_frame: usize,
}

/// What [`TwoLaneQueue::pop`] got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Popped<K> {
    Job(Job<K>),
    /// No job came within the timeout.
    Idle,
    /// [`shutdown`](TwoLaneQueue::shutdown) was called.
    Shutdown,
}

/// The two lanes of the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// Bakes some play uses, in the order they started playing.
    Playing,
    /// Every other bake, in request order.
    Later,
}

struct State<K> {
    playing: VecDeque<Job<K>>,
    later: VecDeque<Job<K>>,
    /// Keys marked playing until cancelled. A job of such a key always goes to the
    /// playing lane, so a bake marked while a worker held it joins that lane when requeued.
    marked: HashSet<K>,
    shutdown: bool,
}

impl<K> State<K> {
    fn take(&mut self) -> Option<Job<K>> {
        self.playing.pop_front().or_else(|| self.later.pop_front())
    }
}

/// Bake jobs in two lanes. Workers block in [`pop`](Self::pop); step mode uses
/// [`try_pop`](Self::try_pop). Workers take the front of the playing lane, else the
/// front of the later lane.
pub struct TwoLaneQueue<K> {
    state: Mutex<State<K>>,
    ready: Condvar,
    playing_waiting: AtomicBool,
}

impl<K: Clone + Eq + Hash + Send> Default for TwoLaneQueue<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + Eq + Hash + Send> TwoLaneQueue<K> {
    pub fn new() -> Self {
        TwoLaneQueue {
            state: Mutex::new(State {
                playing: VecDeque::new(),
                later: VecDeque::new(),
                marked: HashSet::new(),
                shutdown: false,
            }),
            ready: Condvar::new(),
            playing_waiting: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State<K>> {
        self.state.lock().unwrap()
    }

    /// Publishes whether the playing lane has work. Called with the lock held.
    fn sync(&self, s: &State<K>) {
        self.playing_waiting.store(!s.playing.is_empty(), Ordering::Release);
    }

    /// Adds a requested bake to the back of the later lane (the playing lane if its
    /// key is already marked playing).
    pub fn push_later(&self, job: Job<K>) {
        let mut s = self.lock();
        if s.marked.contains(&job.key) {
            s.playing.push_back(job);
        } else {
            s.later.push_back(job);
        }
        self.sync(&s);
        drop(s);
        self.ready.notify_one();
    }

    /// Marks `key` as playing: its jobs in the later lane move to the back of the
    /// playing lane, and a job a worker holds now joins the playing lane when requeued.
    pub fn mark_playing(&self, key: &K) {
        let mut s = self.lock();
        if !s.marked.insert(key.clone()) {
            return;
        }
        let mut i = 0;
        while i < s.later.len() {
            if s.later[i].key == *key {
                let job = s.later.remove(i).unwrap();
                s.playing.push_back(job);
            } else {
                i += 1;
            }
        }
        self.sync(&s);
    }

    /// Takes the most urgent job, blocking while both lanes are empty, for at most about `timeout`.
    pub fn pop(&self, timeout: Duration) -> Popped<K> {
        let mut s = self.lock();
        let mut timed_out = false;
        loop {
            if s.shutdown {
                return Popped::Shutdown;
            }
            if let Some(job) = s.take() {
                self.sync(&s);
                return Popped::Job(job);
            }
            if timed_out {
                return Popped::Idle;
            }
            let (next, waited) = self.ready.wait_timeout(s, timeout).unwrap();
            s = next;
            timed_out = waited.timed_out();
        }
    }

    /// Takes the most urgent job without blocking; `None` when both lanes are empty
    /// or after shutdown.
    pub fn try_pop(&self) -> Option<Job<K>> {
        let mut s = self.lock();
        if s.shutdown {
            return None;
        }
        let job = s.take();
        self.sync(&s);
        job
    }

    /// Whether the playing lane has a job: the sim-bake yield check, one atomic load.
    pub fn playing_waiting(&self) -> bool {
        self.playing_waiting.load(Ordering::Acquire)
    }

    /// Puts a job back at the front of `lane` (a yielding bake). A job whose key is
    /// marked playing goes to the front of the playing lane whatever `lane` says.
    pub fn requeue_front(&self, job: Job<K>, lane: Lane) {
        let mut s = self.lock();
        if lane == Lane::Playing || s.marked.contains(&job.key) {
            s.playing.push_front(job);
        } else {
            s.later.push_front(job);
        }
        self.sync(&s);
        drop(s);
        self.ready.notify_one();
    }

    /// Removes every queued job of `key` and forgets that it plays. The baker calls it
    /// when a bake is cancelled or ends.
    pub fn cancel(&self, key: &K) {
        let mut s = self.lock();
        s.marked.remove(key);
        s.playing.retain(|j| j.key != *key);
        s.later.retain(|j| j.key != *key);
        self.sync(&s);
    }

    /// Jobs waiting in both lanes (`Stats::queue_depth`).
    pub fn len(&self) -> usize {
        let s = self.lock();
        s.playing.len() + s.later.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Wakes every blocked worker; from now on `pop` and `try_pop` return `None`.
    pub fn shutdown(&self) {
        self.lock().shutdown = true;
        self.ready.notify_all();
    }
}
