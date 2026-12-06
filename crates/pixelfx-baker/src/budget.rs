//! The adaptive upload byte cap: each render-thread batch times itself and the cap
//! moves towards the ms target.

use crate::upload::Route;

const KIB: usize = 1024;
const MIB: usize = 1024 * 1024;
/// Batches smaller than this are timer noise and are ignored.
const MIN_BATCH_BYTES: usize = 64 * KIB;
/// Counted batches that only seed the EMA; the cap stays at its start value meanwhile.
const SEED_BATCHES: u32 = 8;
const ALPHA: f64 = 0.2;

/// Start, floor and ceiling of the upload cap in bytes, and the batch ms target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BudgetConfig {
    pub start: usize,
    pub floor: usize,
    pub ceiling: usize,
    pub target_ms: f64,
}

impl BudgetConfig {
    /// RenderingDevice route: 8 MiB start, 1 MiB floor, 32 MiB ceiling, 1 ms.
    pub const RD: BudgetConfig = BudgetConfig { start: 8 * MIB, floor: MIB, ceiling: 32 * MIB, target_ms: 1.0 };
    /// RenderingServer (Compatibility) route: 2 MiB start, 256 KiB floor, 8 MiB ceiling, 1 ms.
    pub const RS: BudgetConfig = BudgetConfig { start: 2 * MIB, floor: 256 * KIB, ceiling: 8 * MIB, target_ms: 1.0 };

    pub fn for_route(route: Route) -> BudgetConfig {
        match route {
            Route::Rd => Self::RD,
            Route::Rs => Self::RS,
        }
    }

    /// The config `AdaptiveBudget::new` uses: a floor above the ceiling swaps with it, both are at least 1 byte, the
    /// start is clamped into `floor ..= ceiling`, and a `target_ms` that is not a positive finite number becomes 1 ms
    /// (the target of both routes).
    pub fn normalized(self) -> BudgetConfig {
        let (floor, ceiling) = if self.floor <= self.ceiling { (self.floor, self.ceiling) } else { (self.ceiling, self.floor) };
        let (floor, ceiling) = (floor.max(1), ceiling.max(1));
        let target_ms = if self.target_ms.is_finite() && self.target_ms > 0.0 { self.target_ms } else { 1.0 };
        BudgetConfig { start: self.start.clamp(floor, ceiling), floor, ceiling, target_ms }
    }
}

/// Bytes admitted to the uploader per game frame. Call [`begin_frame`](Self::begin_frame)
/// at the start of each game frame, [`admit`](Self::admit) per op in urgency order, and
/// [`observe`](Self::observe) with each batch's time.
#[derive(Clone, Debug)]
pub struct AdaptiveBudget {
    cap: usize,
    floor: usize,
    ceiling: usize,
    target_ms: f64,
    ema_ms_per_mib: f64,
    samples: u32,
    used: usize,
    last_batch_ms: Option<f64>,
}

impl AdaptiveBudget {
    /// The EMA starts at the rate the start cap implies (`target_ms / start`), so the
    /// 2× clamp damps the first batches too. `c` is [`normalized`](BudgetConfig::normalized) first.
    pub fn new(c: BudgetConfig) -> AdaptiveBudget {
        let c = c.normalized();
        AdaptiveBudget {
            cap: c.start,
            floor: c.floor,
            ceiling: c.ceiling,
            target_ms: c.target_ms,
            ema_ms_per_mib: c.target_ms * MIB as f64 / c.start as f64,
            samples: 0,
            used: 0,
            last_batch_ms: None,
        }
    }

    /// The current cap in bytes per game frame (`Stats::upload_cap_bytes`).
    pub fn cap(&self) -> usize {
        self.cap
    }

    /// The last observed batch time (`Stats`), counted or not.
    pub fn last_batch_ms(&self) -> Option<f64> {
        self.last_batch_ms
    }

    /// Starts a game frame: the whole cap is free again.
    pub fn begin_frame(&mut self) {
        self.used = 0;
    }

    /// Whether an op of `bytes` may go in this game frame: it fits the remaining cap,
    /// or nothing was admitted yet in this game frame (the one progress exception).
    /// An admitted op is charged to the remaining cap.
    pub fn admit(&mut self, bytes: usize, admitted_this_frame: bool) -> bool {
        let ok = bytes <= self.cap.saturating_sub(self.used) || !admitted_this_frame;
        if ok {
            self.used = self.used.saturating_add(bytes);
        }
        ok
    }

    /// Feeds one render-thread batch's time and size into the cap.
    pub fn observe(&mut self, batch_ms: f64, batch_bytes: usize) {
        self.last_batch_ms = Some(batch_ms);
        if batch_bytes < MIN_BATCH_BYTES {
            return;
        }
        let sample = (batch_ms * MIB as f64 / batch_bytes as f64).min(2.0 * self.ema_ms_per_mib);
        self.ema_ms_per_mib = (1.0 - ALPHA) * self.ema_ms_per_mib + ALPHA * sample;
        self.samples = self.samples.saturating_add(1);
        if self.samples <= SEED_BATCHES {
            return;
        }
        let cap = self.target_ms / self.ema_ms_per_mib * MIB as f64;
        self.cap = cap.clamp(self.floor as f64, self.ceiling as f64) as usize;
    }
}
