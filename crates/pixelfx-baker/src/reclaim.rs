//! Frees large buffers on the bake workers.
//!
//! Workers allocate the frame and page buffers, so glibc keeps them in the workers' malloc arenas. Freeing them on the
//! main or render thread cost up to 4.9 ms for one frame and up to 16 ms per render-thread batch in the Stage 5 demo
//! runs (arena lock and trimming), and a dedicated free thread moved the stalls to the main thread and slowed the
//! workers' own allocations (`docs/measurements/2026-12-06/stage5.md`). So the main thread and the render thread hand
//! such last references to [`free_later`], and the workers drop them: after every painted frame, and every
//! [`IDLE_RECLAIM`] while they have no job.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

type Garbage = Box<dyn Send>;

/// What waits for a worker to drop it. Shared by every baker in the process: any worker may drop any buffer.
static GARBAGE: Mutex<Vec<Garbage>> = Mutex::new(Vec::new());

/// How long an idle worker waits for a job before it drops what [`free_later`] collected.
pub const IDLE_RECLAIM: Duration = Duration::from_millis(50);

/// Hands `value` to the bake workers, which drop it after their next painted frame, or within [`IDLE_RECLAIM`] when
/// they are idle. Without a baker running workers it waits until one does, or until [`reclaim`] runs.
pub fn free_later<T: Send + 'static>(value: T) {
    GARBAGE.lock().unwrap_or_else(PoisonError::into_inner).push(Box::new(value));
}

/// Drops everything [`free_later`] collected, on the calling thread.
pub(crate) fn reclaim() {
    let garbage = std::mem::take(&mut *GARBAGE.lock().unwrap_or_else(PoisonError::into_inner));
    drop(garbage);
}
