//! The scheduler: worker threads paint bakes, the main thread admits their sheet frames and pages to the
//! uploader within the upload byte cap, and released sheet sets are evicted under the VRAM budget.
//!
//! A request becomes a cache entry and waits for an open-bake slot (`max_open_bakes`). Taking a slot creates its
//! canvas (`Uploader::create`) and queues its job. Workers paint frames inside `catch_unwind` and send them over
//! a channel; [`Baker::tick`] uploads them in urgency order (playing bakes in the order they started playing,
//! then the rest in request order), calls `complete` once every frame went out, admits the finished sheet's pages
//! one op at a time, and frees the slot when the set is resident.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pixelfx::core::Layer;
use pixelfx::core::bake::Bake;
use pixelfx::core::fx::{Effect, PostPaint};
use pixelfx::core::math::Rect;

use crate::budget::{AdaptiveBudget, BudgetConfig};
use crate::cache::{Cache, Entry};
use crate::effect::{BakeError, EffectId, Plan, contain, plan, start_checked};
use crate::look::{CacheKey, EffectLook};
use crate::queue::{Job, Lane, Popped, TwoLaneQueue};
use crate::reclaim::{IDLE_RECLAIM, free_later, reclaim};
use crate::stats::Stats;
use crate::upload::{FlushReport, LayerPixels, Page, PageLayout, Route, SetId, TextureRef, UploadError, Uploader, atlas_pages};

const MIB: u64 = 1024 * 1024;
/// Finished-frame messages the channel holds before a worker waits for the main thread to take some. A bounded channel
/// never allocates on `send`: the unbounded one allocates a block every 31 messages, and a worker waiting on its
/// malloc arena there stalled the main thread's `try_recv` for up to 8.7 ms (`docs/measurements/2026-12-06/stage5.md`).
const MESSAGES: usize = 1024;
/// How long `shutdown` waits for the workers to finish their frames before it detaches the rest.
pub const JOIN_DEADLINE: Duration = Duration::from_secs(2);

/// Scheduler settings.
#[derive(Clone)]
pub struct BakerConfig {
    /// Worker threads: `None` = `max(2, logical cores / 4)`; `Some(0)` = step mode, no threads, and
    /// [`Baker::step`] paints on the calling thread.
    pub workers: Option<usize>,
    /// Bakes that may hold a canvas (RD) or frame `Arc`s (RS) at once: `None` = 2 × workers (2 in step mode).
    /// At least 1.
    pub max_open_bakes: Option<usize>,
    /// The upload byte cap: `None` = `BudgetConfig::for_route(route)`.
    pub budget: Option<BudgetConfig>,
    /// The VRAM budget of finished sheets; in-flight canvases are outside it.
    pub vram_budget_bytes: u64,
    /// Runs on the worker on each finished sheet frame of Back, Base and Front, never Light, inside the frame's
    /// `catch_unwind`.
    pub post_paint: Option<PostPaint>,
}

impl Default for BakerConfig {
    fn default() -> Self {
        BakerConfig { workers: None, max_open_bakes: None, budget: None, vram_budget_bytes: 256 * MIB, post_paint: None }
    }
}

impl fmt::Debug for BakerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BakerConfig")
            .field("workers", &self.workers)
            .field("max_open_bakes", &self.max_open_bakes)
            .field("budget", &self.budget)
            .field("vram_budget_bytes", &self.vram_budget_bytes)
            .field("post_paint", &self.post_paint.as_ref().map(|_| "Fn"))
            .finish()
    }
}

/// What one [`Baker::tick`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickReport {
    /// Upload ops admitted this game frame: sheet frames and pages.
    pub admitted_ops: usize,
    /// Their bytes. Above `cap_bytes` only when the op admitted first was larger than the cap (the progress
    /// exception).
    pub admitted_bytes: usize,
    /// The upload cap they were admitted under.
    pub cap_bytes: usize,
    pub flush: FlushReport,
    /// Sets evicted under the VRAM budget (their textures are freed through the uploader).
    pub evicted: Vec<SetId>,
    /// Messages for the engine to log at warning level: failed bakes (once each), the first wasted bake of each
    /// effect, pinned bytes over the budget (once per occurrence).
    pub warnings: Vec<String>,
}

/// Bakes effects on worker threads and schedules their upload through `U`. Main thread only.
pub struct Baker<U: Uploader> {
    uploader: U,
    shared: Arc<Shared>,
    rx: Receiver<Msg>,
    workers: Vec<JoinHandle<()>>,
    step_mode: bool,
    /// Step mode's draw-only bake.
    scratch: Option<(SetId, Bake)>,
    cache: Cache,
    /// Every set waiting for a slot, open or resident; failed and evicted sets leave.
    sets: HashMap<SetId, Set>,
    /// Sets waiting for an open-bake slot, in the queue's two lanes.
    pending: TwoLaneQueue<SetId>,
    open: usize,
    max_open: usize,
    budget: AdaptiveBudget,
    cpu_atlas: bool,
    max_texture_size: u32,
    max_page_bytes: usize,
    next_set: u64,
    /// Orders requests and playing starts.
    order: u64,
    in_flight_bytes: u64,
    cpu_atlas_bytes: u64,
    wasted_warned: HashSet<EffectId>,
    over_budget: bool,
    warnings: Vec<String>,
    /// Counters; the gauges are filled in by `stats()`.
    stats: Stats,
    down: bool,
}

struct Set {
    key: CacheKey,
    effect: &'static Effect,
    plan: Plan,
    requested: u64,
    playing: Option<u64>,
    /// Some from `complete` on.
    crop: Option<Rect>,
    phase: Phase,
}

enum Phase {
    Pending,
    Open(Box<Open>),
    Resident,
}

/// An open bake on the main thread.
struct Open {
    work: Work,
    canvas_bytes: u64,
    /// The bytes `Uploader::create` is charged, until it is admitted.
    create: Option<usize>,
    painted: usize,
    uploaded: usize,
    /// Painted frames not yet uploaded.
    received: BTreeMap<usize, Vec<LayerPixels>>,
    ready: Vec<bool>,
    drawn: Option<Rect>,
    /// RS: every frame, kept for the CPU pages.
    atlas: Vec<Option<Vec<LayerPixels>>>,
    atlas_bytes: u64,
    /// RS: the assembled pages, until `complete`.
    pages: Option<Vec<Page>>,
    /// The crop and page layout, once every frame is painted.
    sheet: Option<(Rect, Vec<PageLayout>)>,
    completed: bool,
    next_page: usize,
}

/// The next thing an open bake needs from the main thread.
enum Op {
    /// `Uploader::create`, `.0` bytes.
    Create(usize),
    /// Upload sheet frame `.0`, `.1` bytes.
    Frame(usize, usize),
    Complete,
    /// Create page `.0`, `.1` bytes.
    Page(usize, usize),
    Done,
    Wait,
}

impl Open {
    fn new(work: Work, plan: &Plan, canvas_bytes: u64, create_bytes: usize, cpu_atlas: bool) -> Open {
        Open {
            work,
            canvas_bytes,
            create: Some(create_bytes),
            painted: 0,
            uploaded: 0,
            received: BTreeMap::new(),
            ready: vec![false; plan.frames],
            drawn: None,
            atlas: if cpu_atlas { vec![None; plan.frames] } else { Vec::new() },
            atlas_bytes: 0,
            pages: None,
            sheet: None,
            completed: false,
            next_page: 0,
        }
    }

    fn next_op(&self, plan: &Plan, cpu_atlas: bool) -> Op {
        if let Some(bytes) = self.create {
            return Op::Create(bytes);
        }
        if let Some((&i, layers)) = self.received.first_key_value() {
            return Op::Frame(i, layers.iter().map(|l| l.bytes.len()).sum());
        }
        let Some((crop, layouts)) = &self.sheet else { return Op::Wait };
        if self.uploaded < plan.frames || (!self.completed && cpu_atlas && self.pages.is_none()) {
            return Op::Wait;
        }
        if !self.completed {
            return Op::Complete;
        }
        match layouts.get(self.next_page) {
            Some(p) => Op::Page(self.next_page, p.bytes(cell(crop)) * plan.layers.len()),
            None => Op::Done,
        }
    }
}

/// What workers share with the main thread.
struct Shared {
    queue: TwoLaneQueue<Work>,
    tx: SyncSender<Msg>,
    post_paint: Option<PostPaint>,
    shutdown: AtomicBool,
}

/// One open bake as the workers see it.
struct SetWork {
    set: SetId,
    effect: &'static Effect,
    look: EffectLook,
    variant: u8,
    plan: Plan,
    sim: bool,
    cancelled: AtomicBool,
    playing: AtomicBool,
    /// A sim bake between two jobs (it yielded).
    bake: Mutex<Option<Bake>>,
    /// RS: the frames and layout to assemble into pages.
    assembly: Mutex<Option<Assembly>>,
}

struct Assembly {
    frames: Vec<Vec<LayerPixels>>,
    crop: Rect,
    layouts: Vec<PageLayout>,
}

/// A queue key: the open bake, compared by its set.
#[derive(Clone)]
struct Work(Arc<SetWork>);

impl PartialEq for Work {
    fn eq(&self, other: &Work) -> bool {
        self.0.set == other.0.set
    }
}

impl Eq for Work {}

impl Hash for Work {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.set.hash(state);
    }
}

enum Msg {
    Frame { set: SetId, index: usize, layers: Vec<LayerPixels>, drawn: Option<Rect> },
    Pages { set: SetId, pages: Vec<Page> },
    Failed { set: SetId, error: BakeError },
}

struct Painted {
    layers: Vec<LayerPixels>,
    drawn: Option<Rect>,
}

impl<U: Uploader> Baker<U> {
    /// Starts the workers (none in step mode). `route` picks the default upload budget and is reported in stats.
    ///
    /// Panics when the OS refuses a worker thread, after stopping the workers already started.
    pub fn new(config: BakerConfig, uploader: U, route: Route) -> Baker<U> {
        let workers = config.workers.unwrap_or_else(|| {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            (cores / 4).max(2)
        });
        let max_open = config.max_open_bakes.unwrap_or(2 * workers.max(1)).max(1);
        let (tx, rx) = sync_channel(MESSAGES);
        let shared = Arc::new(Shared { queue: TwoLaneQueue::new(), tx, post_paint: config.post_paint, shutdown: AtomicBool::new(false) });
        let mut handles = Vec::with_capacity(workers);
        for n in 0..workers {
            let worker = Arc::clone(&shared);
            match std::thread::Builder::new().name(format!("pixelfx-bake-{n}")).spawn(move || work_loop(&worker)) {
                Ok(h) => handles.push(h),
                Err(e) => {
                    // no job was queued yet, so the started workers wait in `pop` and return at once
                    shared.shutdown.store(true, Ordering::Release);
                    shared.queue.shutdown();
                    for h in handles {
                        let _ = h.join();
                    }
                    panic!("spawning pixelfx-bake-{n}: {e}");
                }
            }
        }
        Baker {
            cpu_atlas: uploader.needs_cpu_atlas(),
            max_texture_size: uploader.max_texture_size(),
            max_page_bytes: uploader.max_page_bytes(),
            uploader,
            shared,
            rx,
            workers: handles,
            step_mode: workers == 0,
            scratch: None,
            cache: Cache::new(),
            sets: HashMap::new(),
            pending: TwoLaneQueue::new(),
            open: 0,
            max_open,
            budget: AdaptiveBudget::new(config.budget.unwrap_or(BudgetConfig::for_route(route))),
            next_set: 0,
            order: 0,
            in_flight_bytes: 0,
            cpu_atlas_bytes: 0,
            wasted_warned: HashSet::new(),
            over_budget: false,
            warnings: Vec::new(),
            stats: Stats { budget_bytes: config.vram_budget_bytes, route: Some(route), ..Stats::default() },
            down: false,
        }
    }

    /// The key of `look` and `variant` of `effect`. An entry in the cache (baking, resident or a tombstone) is a
    /// hit; otherwise a bake is queued (a miss) and starts once it takes an open-bake slot. A plan that fails is
    /// tombstoned at once. The request holds no pin.
    pub fn request(&mut self, effect: &'static Effect, look: EffectLook, variant: u8) -> CacheKey {
        let key = CacheKey { effect: EffectId::of(effect), look, variant };
        if self.cache.get(&key).is_some() {
            self.cache.touch(&key);
            self.stats.hits += 1;
            return key;
        }
        self.stats.misses += 1;
        let id = SetId(self.next_set);
        self.next_set += 1;
        if self.cache.insert(key.clone(), id) {
            self.stats.rebakes_after_eviction += 1;
        }
        match plan(effect, &key.look, variant) {
            Ok(plan) => {
                self.order += 1;
                let set = Set { key: key.clone(), effect, plan, requested: self.order, playing: None, crop: None, phase: Phase::Pending };
                self.sets.insert(id, set);
                self.pending.push_later(Job { key: id, next_frame: 0 });
                self.open_slots();
            }
            Err(error) => self.tombstone(effect, &key, error),
        }
        key
    }

    /// Pins `key` (an attachment shows it, or a play uses it); false when it is not in the cache.
    pub fn pin(&mut self, key: &CacheKey) -> bool {
        self.cache.pin(key)
    }

    /// Drops a pin (a play ended, an attachment went). A bake left without pins is cancelled: its jobs leave the
    /// queue, its textures are freed and its slot frees.
    pub fn unpin(&mut self, key: &CacheKey) {
        if self.cache.unpin(key) {
            self.cancel(key, false);
        }
    }

    /// [`unpin`](Self::unpin) for a look that a newer look on the same attachment replaced. A bake it cancels before
    /// any of its frames went to the uploader counts as a wasted bake (`Stats::wasted_bakes`).
    pub fn unpin_replaced(&mut self, key: &CacheKey) {
        if self.cache.unpin(key) {
            self.cancel(key, true);
        }
    }

    /// The first play on `key` started: its bake moves to the end of the playing lane (once).
    pub fn mark_playing(&mut self, key: &CacheKey) {
        let Some(id) = self.cache.get(key).map(|e| e.set) else { return };
        let Some(s) = self.sets.get_mut(&id) else { return };
        if s.playing.is_some() {
            return;
        }
        self.order += 1;
        s.playing = Some(self.order);
        match &s.phase {
            Phase::Pending => self.pending.mark_playing(&id),
            Phase::Open(o) => {
                o.work.0.playing.store(true, Ordering::Release);
                self.shared.queue.mark_playing(&o.work);
            }
            Phase::Resident => {}
        }
    }

    /// Counts a look set on an attachment after `attach` (`Stats::look_changes`).
    pub fn look_changed(&mut self) {
        self.stats.look_changes += 1;
    }

    /// Once per game frame: collects painted frames, opens waiting bakes in free slots, admits frames and pages to
    /// the uploader in urgency order while they fit the upload cap (the first op of the game frame goes whatever
    /// its size), flushes, feeds the batch time to the cap, tombstones the sets the device refused
    /// (`Uploader::take_failed`), and evicts released sets over the VRAM budget.
    pub fn tick(&mut self) -> TickReport {
        self.drain();
        self.open_slots();
        let cap_bytes = self.budget.cap();
        self.budget.begin_frame();
        let (admitted_ops, admitted_bytes) = self.admit();
        let flush = self.uploader.flush();
        if let Some(ms) = flush.batch_ms {
            self.budget.observe(ms, flush.bytes);
            self.stats.worst_batch_ms = self.stats.worst_batch_ms.max(ms);
        }
        for (id, e) in self.uploader.take_failed() {
            self.fail(id, e.into());
        }
        let evicted = self.evict();
        self.open_slots();
        TickReport { admitted_ops, admitted_bytes, cap_bytes, flush, evicted, warnings: std::mem::take(&mut self.warnings) }
    }

    /// Whether sheet frame `index` of `key` went to the uploader: every frame of a resident set, the uploaded
    /// frames of an open one.
    pub fn frame_ready(&self, key: &CacheKey, index: usize) -> bool {
        let Some(s) = self.cache.get(key).and_then(|e| self.sets.get(&e.set)) else { return false };
        match &s.phase {
            Phase::Resident => index < s.plan.frames,
            Phase::Open(o) => o.ready.get(index).copied().unwrap_or(false),
            Phase::Pending => false,
        }
    }

    /// The cache entry of `key`: its state (a `Failed` one draws nothing), pins and set.
    pub fn entry(&self, key: &CacheKey) -> Option<&Entry> {
        self.cache.get(key)
    }

    /// The plan of `key`'s set while it is baking or resident.
    pub fn plan(&self, key: &CacheKey) -> Option<&Plan> {
        self.cache.get(key).and_then(|e| self.sets.get(&e.set)).map(|s| &s.plan)
    }

    /// The crop of `key`'s finished sheet (canvas coordinates), from `complete` on; `None` before. `region` rects
    /// are the whole `plan.size` frame before it and crop-sized after, so drawing offsets by `(crop.x, crop.y)`
    /// from then on.
    pub fn crop(&self, key: &CacheKey) -> Option<Rect> {
        self.cache.get(key).and_then(|e| self.sets.get(&e.set)).and_then(|s| s.crop)
    }

    /// `Uploader::region` of `key`'s set: the texture and rect of sheet frame `index` on `layer`, if resident.
    pub fn region(&self, key: &CacheKey, index: usize, layer: Layer) -> Option<(TextureRef, Rect)> {
        let set = self.cache.get(key)?.set;
        if !self.sets.contains_key(&set) {
            return None;
        }
        self.uploader.region(set, index, layer)
    }

    pub fn uploader(&self) -> &U {
        &self.uploader
    }

    /// Step mode only: paints one sheet frame (or assembles one set's pages) of the most urgent job on the calling
    /// thread. False when there is nothing to do or the baker has workers.
    pub fn step(&mut self) -> bool {
        if !self.step_mode {
            return false;
        }
        while let Some(job) = self.shared.queue.try_pop() {
            if run(&self.shared, job, &mut self.scratch, true) {
                // the channel is bounded and nothing else empties it in step mode; nor do workers free buffers
                self.drain();
                reclaim();
                return true;
            }
        }
        false
    }

    pub fn stats(&self) -> Stats {
        Stats {
            resident_bytes: self.cache.resident_bytes(),
            pinned_bytes: self.cache.pinned_bytes(),
            in_flight_bytes: self.in_flight_bytes,
            open_bakes: self.open,
            cpu_atlas_bytes: self.cpu_atlas_bytes,
            queue_depth: self.pending.len() + self.shared.queue.len(),
            upload_cap_bytes: self.budget.cap() as u64,
            ..self.stats.clone()
        }
    }

    /// Cancels every bake, wakes and joins every worker (a worker in the middle of a frame finishes that frame
    /// first), frees every set through the uploader in `SetId` order and flushes. The baker bakes nothing afterwards.
    /// Workers still inside a frame after [`JOIN_DEADLINE`] (a hung effect) are detached: they end on their own once
    /// that frame returns.
    ///
    /// Returns the warnings no `tick` reported yet, plus one naming the detached workers if any. Also run by `Drop`,
    /// which writes them to stderr; a second call does nothing and returns none.
    pub fn shutdown(&mut self) -> Vec<String> {
        if self.down {
            return Vec::new();
        }
        self.down = true;
        for s in self.sets.values() {
            if let Phase::Open(o) = &s.phase {
                o.work.0.cancelled.store(true, Ordering::Release);
            }
        }
        self.shared.shutdown.store(true, Ordering::Release);
        self.shared.queue.shutdown();
        // A worker blocked on a full channel returns once the receiver is gone.
        self.rx = sync_channel(0).1;
        let deadline = Instant::now() + JOIN_DEADLINE;
        while self.workers.iter().any(|w| !w.is_finished()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        let (finished, hung): (Vec<_>, Vec<_>) = self.workers.drain(..).partition(JoinHandle::is_finished);
        for worker in finished {
            // a worker that died has nothing left to join
            let _ = worker.join();
        }
        if !hung.is_empty() {
            let names: Vec<&str> = hung.iter().map(|w| w.thread().name().unwrap_or("?")).collect();
            self.warnings.push(format!(
                "pixelfx-baker: {} still inside a frame {} s after shutdown; detached (an effect hangs)",
                names.join(", "),
                JOIN_DEADLINE.as_secs()
            ));
        }
        self.scratch = None;
        let mut sets: Vec<(SetId, Set)> = std::mem::take(&mut self.sets).into_iter().collect();
        sets.sort_unstable_by_key(|&(id, _)| id);
        for (id, s) in &sets {
            if !matches!(s.phase, Phase::Pending) {
                self.uploader.free(*id);
            }
        }
        drop(sets);
        self.uploader.flush();
        reclaim();
        self.cache = Cache::new();
        self.open = 0;
        self.in_flight_bytes = 0;
        self.cpu_atlas_bytes = 0;
        std::mem::take(&mut self.warnings)
    }

    fn drain(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Frame { set, index, layers, drawn } => self.on_frame(set, index, layers, drawn),
                Msg::Pages { set, pages } => {
                    if let Some(Phase::Open(o)) = self.sets.get_mut(&set).map(|s| &mut s.phase) {
                        o.pages = Some(pages);
                        self.cpu_atlas_bytes -= o.atlas_bytes;
                        o.atlas_bytes = 0;
                    }
                }
                Msg::Failed { set, error } => {
                    if matches!(self.sets.get(&set).map(|s| &s.phase), Some(Phase::Open(_))) {
                        self.fail(set, error);
                    }
                }
            }
        }
    }

    fn on_frame(&mut self, id: SetId, index: usize, layers: Vec<LayerPixels>, drawn: Option<Rect>) {
        let Some(s) = self.sets.get_mut(&id) else { return };
        let Phase::Open(o) = &mut s.phase else { return };
        o.drawn = match (o.drawn, drawn) {
            (Some(a), Some(b)) => Some(union(a, b)),
            (a, b) => a.or(b),
        };
        if self.cpu_atlas {
            let bytes: u64 = layers.iter().map(|l| l.bytes.len() as u64).sum();
            o.atlas[index] = Some(layers.clone());
            o.atlas_bytes += bytes;
            self.cpu_atlas_bytes += bytes;
        }
        o.received.insert(index, layers);
        o.painted += 1;
        self.cache.progress(&s.key, o.painted, o.uploaded);
        if o.painted < s.plan.frames {
            return;
        }
        // every frame is painted: the crop and page layout are known
        let crop = o.drawn.unwrap_or(Rect { x: 0, y: 0, w: 1, h: 1 });
        match atlas_pages(s.plan.frames, cell(&crop), self.max_texture_size, self.max_page_bytes) {
            Ok(layouts) => {
                if self.cpu_atlas {
                    let frames = o.atlas.drain(..).map(|f| f.expect("every frame is painted")).collect();
                    *lock(&o.work.0.assembly) = Some(Assembly { frames, crop, layouts: layouts.clone() });
                    self.shared.queue.requeue_front(Job { key: o.work.clone(), next_frame: s.plan.frames }, Lane::Later);
                }
                o.sheet = Some((crop, layouts));
            }
            Err(e) => self.fail(id, e.into()),
        }
    }

    /// Opens waiting bakes, most urgent first, while slots are free: queues the job, and the canvas creation as the
    /// bake's first upload op (`admit`). A frame larger than `max_texture_size` fails with `TooLarge` before anything
    /// is created.
    fn open_slots(&mut self) {
        while self.open < self.max_open && !self.down {
            let Some(job) = self.pending.try_pop() else { break };
            let id = job.key;
            self.pending.cancel(&id);
            let Some(s) = self.sets.get_mut(&id) else { continue };
            let [w, h] = s.plan.size;
            if w > self.max_texture_size || h > self.max_texture_size {
                self.fail(id, UploadError::TooLarge.into());
                continue;
            }
            let work = Work(Arc::new(SetWork {
                set: id,
                effect: s.effect,
                look: s.key.look.clone(),
                variant: s.key.variant,
                plan: s.plan.clone(),
                sim: s.effect.create.is_some(),
                cancelled: AtomicBool::new(false),
                playing: AtomicBool::new(s.playing.is_some()),
                bake: Mutex::new(None),
                assembly: Mutex::new(None),
            }));
            if s.playing.is_some() {
                self.shared.queue.mark_playing(&work);
            }
            let canvas = s.plan.frame_bytes() * s.plan.frames as u64;
            let create = self.uploader.create_bytes(&s.plan);
            s.phase = Phase::Open(Box::new(Open::new(work.clone(), &s.plan, canvas, create, self.cpu_atlas)));
            self.open += 1;
            self.in_flight_bytes += canvas;
            self.shared.queue.push_later(Job { key: work, next_frame: 0 });
        }
    }

    /// Admits the open bakes' ops in queue order while they fit the cap; stops at the first that does not. The queue
    /// holds what sheet frames need first, canvases and frames (playing bakes in the order they started playing, then
    /// the rest in request order), then what only finishes sheets, `complete` and pages, in the same set order: a
    /// frame is drawable from its canvas once uploaded, so a page larger than the cap never holds back a frame that is
    /// due.
    fn admit(&mut self) -> (usize, usize) {
        let mut order: Vec<(bool, u64, SetId)> = self
            .sets
            .iter()
            .filter(|(_, s)| matches!(s.phase, Phase::Open(_)))
            .map(|(&id, s)| (s.playing.is_none(), s.playing.unwrap_or(s.requested), id))
            .collect();
        order.sort_unstable();
        let (mut ops, mut bytes) = (0, 0);
        let mut done = Vec::new();
        let mut failed = Vec::new();
        'queue: for finishing in [false, true] {
            for &(_, _, id) in &order {
                if failed.iter().any(|&(f, _)| f == id) {
                    continue;
                }
                let s = self.sets.get_mut(&id).expect("an open set");
                let Phase::Open(o) = &mut s.phase else { continue };
                loop {
                    let op = o.next_op(&s.plan, self.cpu_atlas);
                    if finishing != matches!(op, Op::Complete | Op::Page(..) | Op::Done) {
                        break;
                    }
                    match op {
                        Op::Create(n) => {
                            if !self.budget.admit(n, ops > 0) {
                                break 'queue;
                            }
                            ops += 1;
                            bytes += n;
                            o.create = None;
                            if let Err(e) = self.uploader.create(id, &s.plan) {
                                failed.push((id, e));
                                break;
                            }
                        }
                        Op::Frame(i, n) => {
                            if !self.budget.admit(n, ops > 0) {
                                break 'queue;
                            }
                            let layers = o.received.remove(&i).expect("a painted frame");
                            self.uploader.frame(id, i, layers);
                            o.ready[i] = true;
                            o.uploaded += 1;
                            self.cache.progress(&s.key, o.painted, o.uploaded);
                            ops += 1;
                            bytes += n;
                        }
                        Op::Complete => {
                            let crop = o.sheet.as_ref().expect("a painted sheet").0;
                            self.uploader.complete(id, crop, o.pages.take());
                            o.completed = true;
                            s.crop = Some(crop);
                        }
                        Op::Page(i, n) => {
                            if !self.budget.admit(n, ops > 0) {
                                break 'queue;
                            }
                            ops += 1;
                            bytes += n;
                            if let Err(e) = self.uploader.page(id, i) {
                                failed.push((id, e));
                                break;
                            }
                            o.next_page += 1;
                        }
                        Op::Done => {
                            done.push(id);
                            break;
                        }
                        Op::Wait => break,
                    }
                }
            }
        }
        for id in done {
            self.make_resident(id);
        }
        for (id, e) in failed {
            self.fail(id, e.into());
        }
        (ops, bytes)
    }

    fn make_resident(&mut self, id: SetId) {
        let Some(s) = self.sets.get_mut(&id) else { return };
        let Phase::Open(o) = std::mem::replace(&mut s.phase, Phase::Resident) else { return };
        let (crop, layouts) = o.sheet.as_ref().expect("a completed sheet");
        let sheet: u64 = layouts.iter().map(|p| p.bytes(cell(crop)) as u64).sum();
        self.cache.resident(&s.key, sheet * s.plan.layers.len() as u64);
        self.shared.queue.cancel(&o.work);
        self.open -= 1;
        self.in_flight_bytes -= o.canvas_bytes;
        self.cpu_atlas_bytes -= o.atlas_bytes;
    }

    /// Ends an open bake that will not finish: stops its jobs, frees its textures and its slot.
    fn close(&mut self, id: SetId, o: &Open) {
        o.work.0.cancelled.store(true, Ordering::Release);
        self.shared.queue.cancel(&o.work);
        self.uploader.free(id);
        self.open -= 1;
        self.in_flight_bytes -= o.canvas_bytes;
        self.cpu_atlas_bytes -= o.atlas_bytes;
    }

    /// A waiting, open or resident set failed: it becomes a tombstone and its textures are freed. Its frames are
    /// freed off the main thread.
    fn fail(&mut self, id: SetId, error: BakeError) {
        let Some(s) = self.sets.remove(&id) else { return };
        match &s.phase {
            Phase::Pending => self.pending.cancel(&id),
            Phase::Open(o) => self.close(id, o),
            Phase::Resident => self.uploader.free(id),
        }
        self.tombstone(s.effect, &s.key, error);
        free_later(s);
    }

    fn tombstone(&mut self, effect: &'static Effect, key: &CacheKey, error: BakeError) {
        self.warnings.push(format!(
            "pixelfx-baker: effect `{}` failed for look {:?} variant {}: {error}; it draws nothing and is not retried",
            effect.meta.name, key.look, key.variant
        ));
        self.cache.fail(key, error);
        self.stats.failed += 1;
    }

    /// A bake left without pins: its entry goes, so a later request bakes it anew. A `replaced` one that had no frame
    /// uploaded yet counts as wasted. Its frames are freed off the main thread.
    fn cancel(&mut self, key: &CacheKey, replaced: bool) {
        let Some(e) = self.cache.remove(key) else { return };
        if let Some(s) = self.sets.remove(&e.set) {
            let shown = match &s.phase {
                Phase::Pending => {
                    self.pending.cancel(&e.set);
                    false
                }
                Phase::Open(o) => {
                    self.close(e.set, o);
                    o.uploaded > 0
                }
                Phase::Resident => true,
            };
            if replaced && !shown {
                self.stats.wasted_bakes += 1;
                if self.wasted_warned.insert(key.effect) {
                    self.warnings.push(format!(
                        "pixelfx-baker: effect `{}`: a look was replaced before its first frame was ready; looks that \
                         change every frame waste their bakes (Stats::wasted_bakes; logged once per effect)",
                        s.effect.meta.name
                    ));
                }
            }
            free_later(s);
        }
        self.open_slots();
    }

    fn evict(&mut self) -> Vec<SetId> {
        let budget = self.stats.budget_bytes;
        let gone = self.cache.evict_to(budget);
        for &id in &gone {
            self.uploader.free(id);
            self.sets.remove(&id);
        }
        self.stats.evictions += gone.len() as u64;
        let pinned = self.cache.pinned_bytes();
        let over = pinned > budget;
        if over && !self.over_budget {
            self.warnings.push(format!(
                "pixelfx-baker: pinned sheets hold {:.1} MiB, over the {:.1} MiB VRAM budget",
                pinned as f64 / MIB as f64,
                budget as f64 / MIB as f64
            ));
        }
        self.over_budget = over;
        gone
    }
}

impl<U: Uploader> Drop for Baker<U> {
    fn drop(&mut self) {
        for w in self.shutdown() {
            eprintln!("{w}");
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn cell(crop: &Rect) -> [u32; 2] {
    [crop.w as u32, crop.h as u32]
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

fn work_loop(shared: &Shared) {
    let mut scratch = None;
    loop {
        let job = match shared.queue.try_pop() {
            Some(job) => job,
            None => {
                // idle: let go of the last draw-only canvas and of what the other threads freed before blocking
                scratch = None;
                reclaim();
                match shared.queue.pop(IDLE_RECLAIM) {
                    Popped::Job(job) => job,
                    Popped::Idle => continue,
                    Popped::Shutdown => return,
                }
            }
        };
        run(shared, job, &mut scratch, false);
    }
}

/// Runs one job: a sheet frame of a draw-only bake, frames of a sim bake until it ends, yields or (`one`) after
/// one, or the page assembly. False when the bake was cancelled.
fn run(shared: &Shared, job: Job<Work>, scratch: &mut Option<(SetId, Bake)>, one: bool) -> bool {
    let w = Arc::clone(&job.key.0);
    if w.cancelled.load(Ordering::Acquire) {
        return false;
    }
    if job.next_frame >= w.plan.frames {
        assemble(shared, &w);
    } else if w.sim {
        paint_sim(shared, job, one);
    } else {
        paint_draw(shared, job, scratch);
    }
    true
}

/// Paints one frame of a draw-only bake with `frame_at`, after queueing the next one at the front of its lane so an
/// idle worker can take it meanwhile.
fn paint_draw(shared: &Shared, job: Job<Work>, scratch: &mut Option<(SetId, Bake)>) {
    let w = &job.key.0;
    let i = job.next_frame;
    let last = i + 1 == w.plan.frames;
    if !last {
        shared.queue.requeue_front(Job { key: job.key.clone(), next_frame: i + 1 }, Lane::Later);
    }
    if scratch.as_ref().is_none_or(|(set, _)| *set != w.set) {
        *scratch = None;
        match start_checked(w.effect, &w.look, w.variant, &w.plan) {
            Ok(bake) => *scratch = Some((w.set, bake)),
            Err(e) => {
                failed(shared, w, e);
                return;
            }
        }
    }
    let (_, bake) = scratch.as_mut().expect("a draw-only bake");
    let painted = paint(shared, w, bake, |b| {
        b.frame_at(i);
    });
    if last {
        *scratch = None;
    }
    send(shared, w, i, painted);
}

/// Paints frames of a sim bake in order with `step` until it ends or is cancelled. It yields between frames when
/// the playing lane has a job and it is not playing itself (and after each frame in step mode): the `Bake` waits
/// in its `SetWork` and the job goes back to the front of its lane.
fn paint_sim(shared: &Shared, job: Job<Work>, one: bool) {
    let w = &job.key.0;
    let held = lock(&w.bake).take();
    let mut bake = match held {
        Some(bake) => bake,
        None => match start_checked(w.effect, &w.look, w.variant, &w.plan) {
            Ok(bake) => bake,
            Err(e) => {
                failed(shared, w, e);
                return;
            }
        },
    };
    let mut i = job.next_frame;
    loop {
        if w.cancelled.load(Ordering::Acquire) || shared.shutdown.load(Ordering::Acquire) {
            return;
        }
        let painted = paint(shared, w, &mut bake, |b| {
            b.step();
        });
        let ok = painted.is_ok();
        send(shared, w, i, painted);
        i += 1;
        if !ok || i == w.plan.frames {
            return;
        }
        if one || (!w.playing.load(Ordering::Acquire) && shared.queue.playing_waiting()) {
            *lock(&w.bake) = Some(bake);
            shared.queue.requeue_front(Job { key: job.key.clone(), next_frame: i }, Lane::Later);
            return;
        }
    }
}

/// Paints a frame with `draw`, checks its layers, runs the post-paint hook on its colour layers and collects
/// them, all inside `catch_unwind`.
fn paint(shared: &Shared, w: &SetWork, bake: &mut Bake, draw: impl FnOnce(&mut Bake)) -> Result<Painted, BakeError> {
    contain(|| {
        draw(bake);
        if let Some(layer) = bake.unlisted() {
            return Err(BakeError::UnlistedLayer(layer));
        }
        let f = bake.frame();
        let drawn = w.plan.layers.iter().filter_map(|&l| f.drawn_box(l)).reduce(union);
        let [fw, fh] = w.plan.size;
        let layers = bake
            .rgba()
            .into_iter()
            .map(|(layer, mut px)| {
                if layer != Layer::Light
                    && let Some(post) = &shared.post_paint
                {
                    post(layer, &mut px, fw, fh);
                }
                LayerPixels { layer, bytes: px.into(), w: fw, h: fh }
            })
            .collect();
        Ok(Painted { layers, drawn })
    })?
}

fn send(shared: &Shared, w: &SetWork, index: usize, painted: Result<Painted, BakeError>) {
    match painted {
        Ok(p) => {
            // the receiver is gone only once the baker is, and then nobody waits for frames
            let _ = shared.tx.send(Msg::Frame { set: w.set, index, layers: p.layers, drawn: p.drawn });
            reclaim();
        }
        Err(e) => failed(shared, w, e),
    }
}

/// Stops the bake's other jobs and reports the failure.
fn failed(shared: &Shared, w: &SetWork, error: BakeError) {
    w.cancelled.store(true, Ordering::Release);
    let _ = shared.tx.send(Msg::Failed { set: w.set, error });
}

/// Copies the crop of every frame into its page cell, one `Page` per layout entry and layer (entry-major, layers in
/// plan order), then lets the frames go.
fn assemble(shared: &Shared, w: &SetWork) {
    let Some(a) = lock(&w.assembly).take() else { return };
    let [cw, ch] = cell(&a.crop).map(|v| v as usize);
    let (cx, cy) = (a.crop.x as usize, a.crop.y as usize);
    let fw = w.plan.size[0] as usize;
    let mut pages = Vec::with_capacity(a.layouts.len() * w.plan.layers.len());
    for p in &a.layouts {
        let pw = p.cols as usize * cw;
        for (li, &layer) in w.plan.layers.iter().enumerate() {
            let mut bytes = vec![0; p.bytes(cell(&a.crop))];
            for k in 0..p.frames {
                let src = &a.frames[p.first_frame + k][li].bytes;
                let (x0, y0) = ((k % p.cols as usize) * cw, (k / p.cols as usize) * ch);
                for row in 0..ch {
                    let s = ((cy + row) * fw + cx) * 4;
                    let d = ((y0 + row) * pw + x0) * 4;
                    bytes[d..d + cw * 4].copy_from_slice(&src[s..s + cw * 4]);
                }
            }
            pages.push(Page { layer, first_frame: p.first_frame, cols: p.cols, rows: p.rows, bytes: Some(bytes) });
        }
    }
    drop(a);
    let _ = shared.tx.send(Msg::Pages { set: w.set, pages });
}
