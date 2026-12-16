//! Counters and gauges the baker reports to the game.

use crate::upload::Route;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// Bytes of finished sheets held on the device: colour pages at four bytes a pixel, emission pages at one.
    pub resident_bytes: u64,
    /// Resident bytes of pinned entries; may exceed `budget_bytes`.
    pub pinned_bytes: u64,
    /// The rect bytes of the frames open bakes have painted so far (each layer of a frame is cut to its drawn rect;
    /// colour at four bytes a pixel plus emission at one),
    /// released when the bake ends; outside the eviction budget. A route may hold more while streaming: the
    /// RenderingDevice canvas has a canvas-size cell per frame and drawn layer.
    pub in_flight_bytes: u64,
    /// Bakes holding an open-bake slot.
    pub open_bakes: usize,
    /// Frame bytes kept for CPU atlas assembly.
    pub cpu_atlas_bytes: u64,
    /// The VRAM budget for finished sheets.
    pub budget_bytes: u64,
    /// Bakes waiting for an open-bake slot plus jobs waiting for a worker.
    pub queue_depth: usize,
    /// Requests served by an existing entry.
    pub hits: u64,
    /// Requests that started a bake.
    pub misses: u64,
    /// Entries freed by the budget.
    pub evictions: u64,
    /// Bakes of keys that were evicted before.
    pub rebakes_after_eviction: u64,
    /// Tombstoned (effect, look, variant) entries.
    pub failed: u64,
    /// The current adaptive upload cap per game frame.
    pub upload_cap_bytes: u64,
    /// The slowest render-thread batch so far.
    pub worst_batch_ms: f64,
    /// The sum of the batch times the uploader reported so far, in ms; per upload it is `batch_ms_total / uploads`
    /// (on the RenderingDevice route over a whole run the two cover the same batches but for the last ones).
    pub batch_ms_total: f64,
    /// (Frame, layer) uploads admitted so far (`TickReport::admitted_uploads`).
    pub uploads: u64,
    /// The most uploads admitted in one game frame.
    pub most_uploads_in_a_tick: usize,
    /// Bakes cancelled before any frame went to the uploader because a newer look replaced theirs
    /// (`Baker::unpin_replaced`).
    pub wasted_bakes: u64,
    /// Looks set on attachments after `attach` (`Baker::look_changed`).
    pub look_changes: u64,
    /// The upload route in use, as given to `Baker::new`.
    pub route: Option<Route>,
}
