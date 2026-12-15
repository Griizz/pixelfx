//! The game-facing server: attachments pin the sheet set of their current look, plays draw it with their own clock
//! and placement, and `tick` bakes, uploads and re-records the layer canvas items once per game frame.
//!
//! The rules (variants, the look switch, frame selection, stale ids, pins) live in [`Core`], which is generic over
//! the uploader and draws through a callback, so its tests need no Godot runtime. [`FxServer`] adds the Godot side:
//! the upload route, the layer target sets, logging and shutdown.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Instant;

use godot::builtin::Rid;
use godot::global::godot_warn;
use pixelfx::Anchors;
use pixelfx::core::Layer;
use pixelfx::core::fx::{Effect, Opts};
use pixelfx::core::math::Rect;
use pixelfx_baker::{
    Baker, BakerConfig, CacheKey, EffectId, EffectLook, FlushReport, LayerPixels, Plan, Region, Route, SetId, Shape,
    SheetLayout, State, Stats, TextureRef, TickReport, UploadError, Uploader, take_warnings,
};

use crate::draw::{Placement, PlacementError, Source, TargetSet, TargetSetId, validate};
use crate::rd::RdUploader;
use crate::rs::RsUploader;
use crate::shapes::{AttachError, Shapes};

const MIB: u64 = 1024 * 1024;

/// Plays of at most this many sheet frames count as short effects in [`FxStats::skipped_short_frames`].
pub const SHORT_FRAMES: usize = 20;

/// Server settings.
#[derive(Clone, Debug)]
pub struct FxConfig {
    /// Canvas units per art px (default 1.0); positions round to whole art px. Must be positive.
    pub art_px: f32,
    /// The VRAM budget of finished sheets (default 512 MiB); replaces `baker.vram_budget_bytes`.
    pub vram_budget_bytes: u64,
    /// Workers, `max_open_bakes`, the upload cap and the post-paint hook.
    pub baker: BakerConfig,
    /// `None` picks the route by renderer: RenderingDevice when there is one, else RenderingServer.
    /// `Some(Route::Rs)` forces RenderingServer; `Some(Route::Rd)` asks for RenderingDevice and falls back to
    /// RenderingServer (with a warning) when the renderer has none.
    pub route: Option<Route>,
    /// The light emitting pixels add to their colour (default 1.5, `pixelfx::core::emission::EMIT_SCALE`): the colour
    /// layers' shader adds each emitting pixel's hue times its strength times this, so it passes the glow threshold of
    /// an HDR 2D viewport and blooms. 0 draws no glow. A play overrides it with [`Placement::emit_scaled`]. Must be
    /// finite and not negative.
    pub emit_scale: f32,
}

impl Default for FxConfig {
    fn default() -> Self {
        FxConfig {
            art_px: 1.0,
            vram_budget_bytes: 512 * MIB,
            baker: BakerConfig::default(),
            route: None,
            emit_scale: pixelfx::core::emission::EMIT_SCALE,
        }
    }
}

/// An attachment; stale after `detach`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Handle {
    index: u32,
    generation: u32,
}

/// A play; stale once it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayId {
    index: u32,
    generation: u32,
}

/// The baker's counters plus the server's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxStats {
    pub baker: Stats,
    /// Live attachments.
    pub attachments: usize,
    /// Live plays.
    pub plays: usize,
    /// Library time: how long the last `FxServer::tick` took on the main thread, in ms.
    pub last_tick_ms: f64,
    /// The upload batch of the last tick, in ms (render-thread time on RD, main-thread time on RS); `None` when the
    /// tick uploaded nothing or the RD batch had not reported back yet.
    pub last_batch_ms: Option<f64>,
    /// The (frame, layer) uploads admitted by the last tick (`TickReport::admitted_uploads`): with `last_batch_ms`, what
    /// the batch cost per upload.
    pub last_uploads: usize,
    /// Sheet frames that were due at some tick while their play ran but never resident while due. Plays on failed
    /// looks do not count.
    pub skipped_frames: u64,
    /// The part of `skipped_frames` from plays of at most [`SHORT_FRAMES`] sheet frames.
    pub skipped_short_frames: u64,
}

/// Bakes pixelfx effects for a Godot game and draws them into its layer target sets. Main thread only (`!Send`).
pub struct FxServer {
    core: Core<AnyUploader>,
    emit_scale: f32,
    sets: Vec<TargetSet>,
    shapes: Shapes,
    last_tick_ms: f64,
    last_batch_ms: Option<f64>,
    last_uploads: usize,
    _main_thread: PhantomData<*const ()>,
}

impl FxServer {
    /// Starts the bake workers and picks the upload route (see [`FxConfig::route`]).
    pub fn new(config: FxConfig) -> FxServer {
        let FxConfig { art_px, vram_budget_bytes, mut baker, route, emit_scale } = config;
        assert!(art_px.is_finite() && art_px > 0.0, "FxConfig::art_px must be positive, got {art_px}");
        assert!(emit_scale.is_finite() && emit_scale >= 0.0, "FxConfig::emit_scale must not be negative, got {emit_scale}");
        baker.vram_budget_bytes = vram_budget_bytes;
        let rd = if route == Some(Route::Rs) { None } else { RdUploader::new() };
        let (uploader, route) = match rd {
            Some(rd) => (AnyUploader::Rd(rd), Route::Rd),
            None => {
                if route == Some(Route::Rd) {
                    godot_warn!(
                        "pixelfx-godot: FxConfig::route asks for the RenderingDevice route, but this renderer has no \
                         RenderingDevice; using the RenderingServer route"
                    );
                }
                (AnyUploader::Rs(RsUploader::new()), Route::Rs)
            }
        };
        FxServer {
            core: Core::new(Baker::new(baker, uploader, route), art_px),
            emit_scale,
            sets: Vec::new(),
            shapes: Shapes::default(),
            last_tick_ms: 0.0,
            last_batch_ms: None,
            last_uploads: 0,
            _main_thread: PhantomData,
        }
    }

    /// Registers the game's four parent canvas items (Back, Base, Front, Light), already placed and z-ordered. The
    /// library adds one child under each and leaves the parents untouched.
    pub fn target_set(&mut self, parents: [Rid; 4]) -> TargetSetId {
        self.sets.push(TargetSet::new(parents, self.core.art_px, self.emit_scale));
        TargetSetId(self.sets.len() as u32 - 1)
    }

    /// An actor shape from a mask: one byte per pixel, row-major, any non-zero byte is body (a 0/1 mask or an alpha
    /// channel). `pivot` is the feet point in mask pixels; `None` anchors follow the stock 1× proportions. Panics if
    /// `mask` does not hold `size[0] * size[1]` bytes.
    pub fn register_shape(&mut self, mask: &[u8], size: [u32; 2], pivot: [f32; 2], anchors: Option<Anchors>) -> Shape {
        self.shapes.register(mask, size, pivot, anchors)
    }

    /// Attaches `effect` with the look of `opts` (rounded to its steps) and `shape`, drawing into `set`. Takes the
    /// next variant of that look, pins it and requests its bake; draws nothing by itself. Panics if `set` is not
    /// from this server.
    pub fn attach(&mut self, effect: &'static Effect, opts: &Opts, shape: Option<Shape>, set: TargetSetId) -> Result<Handle, AttachError> {
        assert!((set.0 as usize) < self.sets.len(), "attach: {set:?} is not a target set of this FxServer");
        self.core.attach(effect, opts, shape, set)
    }

    /// Changes the look of `h` (rounded against its own effect, keeping its shape). When the new look's first frame
    /// is already drawable (another attachment showed it) it switches in this call; otherwise the old look keeps
    /// drawing for new spawns until it is. A stale handle is ignored.
    pub fn set_look(&mut self, h: Handle, opts: &Opts) -> Result<(), AttachError> {
        self.core.set_look(h, opts)
    }

    /// Changes the actor shape of `h`, keeping its options: a new look that switches like [`set_look`](Self::set_look)
    /// does. For an enemy whose body frame changes, pass the shape of the new frame. `NeedsShape` if the effect paints
    /// around an actor and `shape` is `None`. A stale handle is ignored.
    pub fn set_shape(&mut self, h: Handle, shape: Option<Shape>) -> Result<(), AttachError> {
        self.core.set_shape(h, shape)
    }

    /// Starts a play of `h`'s current look with its own clock and placement.
    pub fn spawn(&mut self, h: Handle, p: Placement) -> Result<PlayId, PlacementError> {
        self.core.spawn(h, p)
    }

    /// Moves a play; never bakes. A stale id is ignored.
    pub fn place(&mut self, id: PlayId, p: Placement) -> Result<(), PlacementError> {
        self.core.place(id, p)
    }

    /// Ends a play (looping plays end only this way). A stale id is ignored.
    pub fn stop(&mut self, id: PlayId) {
        self.core.stop(id);
    }

    /// Drops `h`'s pins; its live plays still finish. A stale handle is ignored.
    pub fn detach(&mut self, h: Handle) {
        self.core.detach(h);
    }

    /// Once per game frame, on the main thread: collects painted frames, uploads within the byte cap, evicts,
    /// switches looks whose new first frame is ready, advances every play by `dt` seconds and re-records the layer
    /// canvas items. Logs the baker's warnings at warning level, each once as it arrives.
    pub fn tick(&mut self, dt: f64) {
        let started = Instant::now();
        for set in &mut self.sets {
            set.begin();
        }
        let sets = &mut self.sets;
        let report = self.core.tick(dt, |set, layer, tex, src, source, p, group| {
            sets[set.0 as usize].draw(layer, tex, src, source, p, group.0);
        });
        for set in &mut self.sets {
            set.end();
        }
        let looks = take_warnings();
        for warning in report.warnings.iter().chain(&looks) {
            godot_warn!("{warning}");
        }
        self.last_batch_ms = report.flush.batch_ms;
        self.last_uploads = report.admitted_uploads;
        self.last_tick_ms = started.elapsed().as_secs_f64() * 1e3;
    }

    pub fn stats(&self) -> FxStats {
        FxStats { last_tick_ms: self.last_tick_ms, last_batch_ms: self.last_batch_ms, last_uploads: self.last_uploads, ..self.core.stats() }
    }
}

impl Drop for FxServer {
    /// Frees the canvas items and the Light material first, so nothing draws a texture any more, then cancels every
    /// bake, joins the workers and frees every texture (`Baker::shutdown`, then the uploader's own drop), and logs the
    /// warnings shutdown reports.
    fn drop(&mut self) {
        for set in self.sets.drain(..) {
            set.free();
        }
        for warning in self.core.baker.shutdown() {
            godot_warn!("{warning}");
        }
    }
}

/// The uploader of the route in use.
enum AnyUploader {
    Rd(RdUploader),
    Rs(RsUploader),
}

macro_rules! route {
    ($self:ident, $u:ident => $e:expr) => {
        match $self {
            AnyUploader::Rd($u) => $e,
            AnyUploader::Rs($u) => $e,
        }
    };
}

impl Uploader for AnyUploader {
    fn needs_cpu_atlas(&self) -> bool {
        route!(self, u => u.needs_cpu_atlas())
    }
    fn max_texture_size(&self) -> u32 {
        route!(self, u => u.max_texture_size())
    }
    fn max_page_bytes(&self) -> usize {
        route!(self, u => u.max_page_bytes())
    }
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        route!(self, u => u.create(set, plan))
    }
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        route!(self, u => u.frame(set, index, layers))
    }
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, pages: Option<Vec<Vec<u8>>>) {
        route!(self, u => u.complete(set, sheet, pages))
    }
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        route!(self, u => u.page(set, index))
    }
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region> {
        route!(self, u => u.region(set, index, layer))
    }
    fn free(&mut self, set: SetId) {
        route!(self, u => u.free(set))
    }
    fn flush(&mut self) -> FlushReport {
        route!(self, u => u.flush())
    }
    fn take_failed(&mut self) -> Vec<(SetId, UploadError)> {
        route!(self, u => u.take_failed())
    }
}

/// Whether `p` is drawable for `effect`: its mode declared in `meta.placements`, a quarter turn in `0..=3` (a strip
/// along its snapped points), a free angle only with `meta.free_angle`.
fn check(effect: &Effect, p: &Placement, art_px: f32) -> Result<(), PlacementError> {
    validate(p, effect.meta.placements, effect.meta.free_angle, art_px)
}

/// `AttachError::NeedsShape` for an effect that paints around an actor attached without a shape.
fn check_shape(effect: &Effect, shape: Option<&Shape>) -> Result<(), AttachError> {
    if effect.meta.actor != 0 && shape.is_none() { Err(AttachError::NeedsShape) } else { Ok(()) }
}

/// The look switch: an attachment moves its new spawns to its pending look once that look's first sheet frame is
/// drawable, or once it failed (an attachment whose look failed draws nothing; it does not keep its previous look).
/// Until then the old look stays pinned and new spawns keep using it.
fn switch_now(state: Option<&State>, frame0_drawable: bool) -> bool {
    frame0_drawable || matches!(state, None | Some(State::Failed(_)))
}

/// Whether sheet frame `index` of `key` is drawable on every layer: each layer has a resident region, which is empty
/// where the frame draws nothing (a set with a texture the device refused is reported failed instead). A frame that
/// draws on no layer is drawable once it was sent.
fn drawable<U: Uploader>(baker: &Baker<U>, key: &CacheKey, index: usize) -> bool {
    Layer::ALL.iter().all(|&layer| baker.region(key, index, layer).is_some())
}

/// Values by `(index, generation)`: removing a value bumps its slot's generation, so ids of removed values stay
/// stale when the slot is reused.
struct Slots<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    len: usize,
}

struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots { slots: Vec::new(), free: Vec::new(), len: 0 }
    }
}

impl<T> Slots<T> {
    fn insert(&mut self, value: T) -> (u32, u32) {
        self.len += 1;
        match self.free.pop() {
            Some(index) => {
                let slot = &mut self.slots[index as usize];
                slot.value = Some(value);
                (index, slot.generation)
            }
            None => {
                self.slots.push(Slot { generation: 0, value: Some(value) });
                (self.slots.len() as u32 - 1, 0)
            }
        }
    }

    fn get(&self, index: u32, generation: u32) -> Option<&T> {
        self.slots.get(index as usize).filter(|s| s.generation == generation)?.value.as_ref()
    }

    fn get_mut(&mut self, index: u32, generation: u32) -> Option<&mut T> {
        self.slots.get_mut(index as usize).filter(|s| s.generation == generation)?.value.as_mut()
    }

    fn remove(&mut self, index: u32, generation: u32) -> Option<T> {
        let slot = self.slots.get_mut(index as usize).filter(|s| s.generation == generation)?;
        let value = slot.value.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(index);
        self.len -= 1;
        Some(value)
    }
}

/// One variant counter per (effect, rounded look), shared by every attachment holding that look as its current or
/// pending one; `meta.variants` wraps it. A counter goes once no attachment holds its look, so the looks (and the
/// shapes in them) of past attachments are not kept.
#[derive(Default)]
struct Variants(HashMap<EffectId, HashMap<EffectLook, Counter>>);

struct Counter {
    next: u8,
    holders: u32,
}

impl Variants {
    /// One more attachment holds `look`; its next variant. Effects with one variant always get 0 and keep no counter.
    fn hold(&mut self, effect: &'static Effect, look: &EffectLook) -> u8 {
        if effect.meta.variants <= 1 {
            return 0;
        }
        let looks = self.0.entry(EffectId::of(effect)).or_default();
        if !looks.contains_key(look) {
            looks.insert(look.clone(), Counter { next: 0, holders: 0 });
        }
        looks.get_mut(look).expect("a counter was just inserted").holders += 1;
        self.next(effect, look)
    }

    /// The next variant of `look`, which an attachment holds.
    fn next(&mut self, effect: &'static Effect, look: &EffectLook) -> u8 {
        let count = effect.meta.variants;
        if count <= 1 {
            return 0;
        }
        let counter = self.0.get_mut(&EffectId::of(effect)).and_then(|l| l.get_mut(look)).expect("a held look");
        let variant = counter.next % count;
        counter.next = (variant + 1) % count;
        variant
    }

    /// One attachment fewer holds `look`; its counter goes with the last.
    fn release(&mut self, effect: &'static Effect, look: &EffectLook) {
        if effect.meta.variants <= 1 {
            return;
        }
        let id = EffectId::of(effect);
        let Some(looks) = self.0.get_mut(&id) else { return };
        let Some(counter) = looks.get_mut(look) else { return };
        counter.holders -= 1;
        if counter.holders == 0 {
            looks.remove(look);
            if looks.is_empty() {
                self.0.remove(&id);
            }
        }
    }
}

/// A sheet set's frame count, rate and looping, from its plan.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Timing {
    frames: usize,
    fps: f64,
    looping: bool,
}

impl Timing {
    /// For a play whose look failed before it had a plan: one frame at the effect's rate, so a non-looping play ends
    /// by itself.
    fn fallback(effect: &Effect) -> Timing {
        let fps = effect.meta.fps;
        Timing { frames: 1, fps: if fps.is_finite() && fps > 0.0 { fps } else { 1.0 }, looping: effect.meta.loop_ }
    }
}

/// What a play shows this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    Frame(usize),
    Nothing,
    Ended,
}

/// A play's clock. Frame numbers here are absolute (they keep counting across loops).
#[derive(Clone, Debug, Default)]
struct Clock {
    /// Seconds since spawn: the summed `dt` of every tick after the first.
    elapsed: f64,
    started: bool,
    /// The frame due at the last tick, and whether it was ready at a tick while due.
    due: Option<u64>,
    due_shown: bool,
    /// The newest frame drawn.
    shown: Option<u64>,
}

impl Clock {
    /// Advances by `dt`, except on the play's first tick: a play shows its first frame in the game frame of its spawn.
    fn advance(&mut self, dt: f64) {
        if self.started {
            self.elapsed += dt;
        } else {
            self.started = true;
        }
    }

    /// The sheet frame to draw: the newest ready frame at or before the one due (frames not ready are skipped,
    /// never waited for), `Nothing` when none of them is ready, `Ended` once a non-looping play is past its last
    /// frame. A looping play wraps and looks back only within its current loop. Each frame that stops being due
    /// without having been ready at any tick while due adds 1 to `skipped`, when given.
    fn show(&mut self, t: &Timing, mut ready: impl FnMut(usize) -> bool, skipped: Option<&mut u32>) -> Show {
        let due = (self.elapsed * t.fps + 1e-9).floor().max(0.0) as u64;
        let frames = t.frames.max(1) as u64;
        if self.due.is_some_and(|d| d != due)
            && !self.due_shown
            && let Some(skipped) = skipped
        {
            *skipped += 1;
        }
        if !t.looping && due >= frames {
            return Show::Ended;
        }
        if self.due != Some(due) {
            self.due = Some(due);
            self.due_shown = false;
        }
        let start = due - due % frames;
        let shown = self.shown.filter(|&s| s >= start);
        // Frames up to `shown` were searched already; ready frames stay ready.
        let from = shown.map_or(start, |s| s + 1);
        for f in (from..=due).rev() {
            if ready((f - start) as usize) {
                self.due_shown |= f == due;
                self.shown = Some(f);
                return Show::Frame((f - start) as usize);
            }
        }
        match shown {
            Some(s) => Show::Frame((s - start) as usize),
            None => Show::Nothing,
        }
    }
}

/// A key that live plays use, with its plan's parts that drawing needs.
struct KeyRec {
    key: CacheKey,
    plays: u32,
    /// `None` when the key failed before it had a plan.
    timing: Option<Timing>,
    origin: [i32; 2],
    /// `plan.size[0]`: a strip's tiling period.
    frame_w: u32,
}

/// The keys of live plays, interned so a tick looks each up in the baker once, not once per play.
#[derive(Default)]
struct Keys {
    ids: HashMap<CacheKey, u32>,
    recs: Vec<Option<KeyRec>>,
    free: Vec<u32>,
}

impl Keys {
    /// One more play on `key`.
    fn intern<U: Uploader>(&mut self, key: CacheKey, baker: &Baker<U>) -> u32 {
        if let Some(&k) = self.ids.get(&key) {
            self.recs[k as usize].as_mut().expect("an interned key").plays += 1;
            return k;
        }
        let plan = baker.plan(&key);
        let rec = KeyRec {
            key: key.clone(),
            plays: 1,
            timing: plan.map(|p| Timing { frames: p.frames, fps: p.fps, looping: p.looping }),
            origin: plan.map_or([0, 0], |p| p.origin),
            frame_w: plan.map_or(0, |p| p.size[0]),
        };
        let k = match self.free.pop() {
            Some(k) => {
                self.recs[k as usize] = Some(rec);
                k
            }
            None => {
                self.recs.push(Some(rec));
                self.recs.len() as u32 - 1
            }
        };
        self.ids.insert(key, k);
        k
    }

    fn get(&self, k: u32) -> &KeyRec {
        self.recs[k as usize].as_ref().expect("an interned key")
    }

    /// One play fewer on `k`: `unpin` drops its pin, and the key leaves once no play uses it.
    fn release(&mut self, k: u32, unpin: impl FnOnce(&CacheKey)) {
        let rec = self.recs[k as usize].as_mut().expect("an interned key");
        unpin(&rec.key);
        rec.plays -= 1;
        if rec.plays == 0 {
            let rec = self.recs[k as usize].take().expect("an interned key");
            self.ids.remove(&rec.key);
            self.free.push(k);
        }
    }
}

struct Attachment {
    effect: &'static Effect,
    set: TargetSetId,
    /// The key new spawns use; pinned. Its look holds the attachment's shape.
    current: CacheKey,
    /// A newer look waiting for its first frame; pinned.
    pending: Option<CacheKey>,
    /// Whether `current`'s variant still waits for its first spawn.
    fresh: bool,
}

impl Attachment {
    /// The look asked for last: the pending one, else the current one.
    fn latest(&self) -> &EffectLook {
        &self.pending.as_ref().unwrap_or(&self.current).look
    }
}

struct Play {
    effect: &'static Effect,
    /// Interned in `Keys`; pinned.
    key: u32,
    set: TargetSetId,
    placement: Placement,
    clock: Clock,
}

/// Where a key's frames are this tick: its set.
struct View {
    set: SetId,
}

/// The server's rules, engine-free: attachments, plays, pins, variants, the look switch and frame selection over a
/// baker with uploader `U`.
struct Core<U: Uploader> {
    baker: Baker<U>,
    /// Canvas units per art px.
    art_px: f32,
    attachments: Slots<Attachment>,
    plays: Slots<Play>,
    /// Plays in spawn order, so later spawns of a sheet set draw on top of earlier ones in each layer; ended plays
    /// leave at the next tick.
    order: Vec<PlayId>,
    keys: Keys,
    variants: Variants,
    /// Attachments that may have a pending look.
    switching: Vec<Handle>,
    /// Per interned key, rebuilt each tick.
    views: Vec<Option<View>>,
    ended: Vec<PlayId>,
    skipped_frames: u64,
    skipped_short_frames: u64,
}

impl<U: Uploader> Core<U> {
    fn new(baker: Baker<U>, art_px: f32) -> Core<U> {
        Core {
            baker,
            art_px,
            attachments: Slots::default(),
            plays: Slots::default(),
            order: Vec::new(),
            keys: Keys::default(),
            variants: Variants::default(),
            switching: Vec::new(),
            views: Vec::new(),
            ended: Vec::new(),
            skipped_frames: 0,
            skipped_short_frames: 0,
        }
    }

    /// An attachment takes `look`: holds its variant counter, requests the next variant and pins it.
    fn take_variant(&mut self, effect: &'static Effect, look: EffectLook) -> CacheKey {
        let variant = self.variants.hold(effect, &look);
        let key = self.baker.request(effect, look, variant);
        self.baker.pin(&key);
        key
    }

    fn attach(&mut self, effect: &'static Effect, opts: &Opts, shape: Option<Shape>, set: TargetSetId) -> Result<Handle, AttachError> {
        check_shape(effect, shape.as_ref())?;
        let key = self.take_variant(effect, EffectLook::new(effect, opts, shape));
        let (index, generation) = self.attachments.insert(Attachment { effect, set, current: key, pending: None, fresh: true });
        Ok(Handle { index, generation })
    }

    fn set_look(&mut self, h: Handle, opts: &Opts) -> Result<(), AttachError> {
        let Some(a) = self.attachments.get(h.index, h.generation) else { return Ok(()) };
        let effect = a.effect;
        let shape = a.latest().shape().cloned();
        check_shape(effect, shape.as_ref())?;
        self.change_look(h, EffectLook::new(effect, opts, shape));
        Ok(())
    }

    fn set_shape(&mut self, h: Handle, shape: Option<Shape>) -> Result<(), AttachError> {
        let Some(a) = self.attachments.get(h.index, h.generation) else { return Ok(()) };
        let effect = a.effect;
        check_shape(effect, shape.as_ref())?;
        let latest = a.latest();
        if latest.shape() == shape.as_ref() {
            return Ok(());
        }
        let look = EffectLook::new(effect, &latest.opts(effect), shape);
        self.change_look(h, look);
        Ok(())
    }

    /// Moves live attachment `h` to `look`: back to the look it shows drops the pending one; otherwise the new look
    /// takes a variant and switches at once if its frame 0 is drawable (or it failed), else once it is.
    fn change_look(&mut self, h: Handle, look: EffectLook) {
        let a = self.attachments.get(h.index, h.generation).expect("a live attachment");
        let effect = a.effect;
        if a.pending.as_ref().is_some_and(|k| k.look == look) {
            return;
        }
        let new = if a.current.look == look {
            None
        } else {
            self.baker.look_changed();
            Some(self.take_variant(effect, look))
        };
        let a = self.attachments.get_mut(h.index, h.generation).expect("a live attachment");
        let old = std::mem::replace(&mut a.pending, new);
        if let Some(old) = &old {
            self.baker.unpin_replaced(old);
            self.variants.release(effect, &old.look);
        }
        let switched = Self::switch(a, &mut self.baker, &mut self.variants);
        if !switched && old.is_none() {
            self.switching.push(h);
        }
    }

    /// Moves `a` to its pending look once [`switch_now`] allows; whether no pending look is left.
    fn switch(a: &mut Attachment, baker: &mut Baker<U>, variants: &mut Variants) -> bool {
        let Some(new) = &a.pending else { return true };
        if !switch_now(baker.entry(new).map(|e| &e.state), drawable(baker, new, 0)) {
            return false;
        }
        let new = a.pending.take().expect("a pending look");
        let old = std::mem::replace(&mut a.current, new);
        a.fresh = true;
        baker.unpin_replaced(&old);
        variants.release(a.effect, &old.look);
        true
    }

    fn spawn(&mut self, h: Handle, p: Placement) -> Result<PlayId, PlacementError> {
        let a = self.attachments.get_mut(h.index, h.generation).ok_or(PlacementError::StaleHandle)?;
        let effect = a.effect;
        check(effect, &p, self.art_px)?;
        let key = if std::mem::take(&mut a.fresh) {
            a.current.clone()
        } else {
            // Re-requests a variant that was evicted; a failed one stays a tombstone and draws nothing.
            let look = a.current.look.clone();
            let variant = self.variants.next(effect, &look);
            self.baker.request(effect, look, variant)
        };
        let set = a.set;
        self.baker.pin(&key);
        self.baker.mark_playing(&key);
        let key = self.keys.intern(key, &self.baker);
        let (index, generation) = self.plays.insert(Play { effect, key, set, placement: p, clock: Clock::default() });
        let id = PlayId { index, generation };
        self.order.push(id);
        Ok(id)
    }

    fn place(&mut self, id: PlayId, p: Placement) -> Result<(), PlacementError> {
        let Some(play) = self.plays.get_mut(id.index, id.generation) else { return Ok(()) };
        check(play.effect, &p, self.art_px)?;
        play.placement = p;
        Ok(())
    }

    fn stop(&mut self, id: PlayId) {
        if let Some(play) = self.plays.remove(id.index, id.generation) {
            self.end(&play);
        }
    }

    fn end(&mut self, play: &Play) {
        let baker = &mut self.baker;
        self.keys.release(play.key, |key| baker.unpin(key));
    }

    fn detach(&mut self, h: Handle) {
        if let Some(a) = self.attachments.remove(h.index, h.generation) {
            self.baker.unpin(&a.current);
            self.variants.release(a.effect, &a.current.look);
            if let Some(pending) = &a.pending {
                self.baker.unpin(pending);
                self.variants.release(a.effect, &pending.look);
            }
        }
    }

    /// Ticks the baker, switches looks, then advances every play in spawn order and calls `draw(set, layer, texture,
    /// src, source, placement, sheet set)` for each layer of its frame that is resident and not empty; `source` places
    /// `src` in the frame.
    fn tick(&mut self, dt: f64, mut draw: impl FnMut(TargetSetId, Layer, TextureRef, Rect, Source, &Placement, SetId)) -> TickReport {
        let report = self.baker.tick();
        self.switch_looks();

        let baker = &self.baker;
        self.views.clear();
        self.views.extend(self.keys.recs.iter().map(|rec| {
            let rec = rec.as_ref()?;
            let entry = baker.entry(&rec.key)?;
            if matches!(entry.state, State::Failed(_)) {
                return None;
            }
            Some(View { set: entry.set })
        }));

        let uploader = baker.uploader();
        let plays = &mut self.plays;
        self.order.retain(|&id| plays.get(id.index, id.generation).is_some());
        for &id in &self.order {
            let play = plays.get_mut(id.index, id.generation).expect("a live play");
            play.clock.advance(dt);
            let rec = self.keys.get(play.key);
            let view = self.views[play.key as usize].as_ref().filter(|_| rec.timing.is_some());
            let timing = rec.timing.unwrap_or_else(|| Timing::fallback(play.effect));
            let mut skipped = 0;
            let show = match view {
                Some(v) => {
                    let ready = |i| Layer::ALL.iter().all(|&l| uploader.region(v.set, i, l).is_some());
                    play.clock.show(&timing, ready, Some(&mut skipped))
                }
                None => play.clock.show(&timing, |_| false, None),
            };
            if skipped > 0 {
                self.skipped_frames += u64::from(skipped);
                if timing.frames <= SHORT_FRAMES {
                    self.skipped_short_frames += u64::from(skipped);
                }
            }
            match (show, view) {
                (Show::Ended, _) => self.ended.push(id),
                (Show::Frame(i), Some(v)) => {
                    for layer in Layer::ALL {
                        if let Some(r) = uploader.region(v.set, i, layer).filter(|r| !r.is_empty()) {
                            let source = Source { frame_w: rec.frame_w, offset: r.at, origin: rec.origin };
                            draw(play.set, layer, r.texture, r.rect, source, &play.placement, v.set);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut ended = std::mem::take(&mut self.ended);
        for id in ended.drain(..) {
            self.stop(id);
        }
        self.ended = ended;
        report
    }

    fn switch_looks(&mut self) {
        let (attachments, baker, variants) = (&mut self.attachments, &mut self.baker, &mut self.variants);
        self.switching.retain(|h| {
            let Some(a) = attachments.get_mut(h.index, h.generation) else { return false };
            !Self::switch(a, baker, variants)
        });
    }

    fn stats(&self) -> FxStats {
        FxStats {
            baker: self.baker.stats(),
            attachments: self.attachments.len,
            plays: self.plays.len,
            skipped_frames: self.skipped_frames,
            skipped_short_frames: self.skipped_short_frames,
            ..FxStats::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::sync::Arc;

    use godot::builtin::{Color, Vector2};
    use pixelfx::core::Painter;
    use pixelfx::core::fx::Meta;
    use pixelfx::core::js::json_parse;
    use pixelfx::core::painter::Mask;
    use pixelfx::{Actor, Placements, ShapeId};
    use pixelfx_baker::{BakeError, Entry, PageFormat};

    use super::*;
    use crate::draw::Rotation;

    const RED: u32 = 0xff00_00ff;

    /// Records what the baker sends; `region` follows the uploader contract: each frame's drawn box per layer, at its
    /// sheet cell once complete. Sets in `withheld` are sent but not drawable; a layer in `unbound` has no bound texture
    /// yet, so its drawn frames have no region (as on the RenderingDevice route while a layer's canvas is not bound),
    /// while a layer a frame draws nothing on still answers empty; sets in `refuse` are reported failed once created.
    #[derive(Default)]
    struct Fake {
        plans: HashMap<SetId, Plan>,
        sent: HashMap<(SetId, usize), [Option<Rect>; 4]>,
        sheets: HashMap<SetId, Arc<SheetLayout>>,
        freed: Vec<SetId>,
        withheld: RefCell<HashSet<SetId>>,
        unbound: RefCell<HashSet<(SetId, usize)>>,
        refuse: RefCell<Vec<SetId>>,
    }

    impl Uploader for Fake {
        fn needs_cpu_atlas(&self) -> bool {
            false
        }
        fn max_texture_size(&self) -> u32 {
            4096
        }
        fn max_page_bytes(&self) -> usize {
            8 << 20
        }
        fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
            self.plans.insert(set, plan.clone());
            Ok(())
        }
        fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
            let mut boxes = [None; 4];
            for l in layers {
                boxes[l.layer as usize] = Some(l.rect);
            }
            self.sent.insert((set, index), boxes);
        }
        fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, _pages: Option<Vec<Vec<u8>>>) {
            self.sheets.insert(set, sheet);
        }
        fn page(&mut self, _set: SetId, _index: usize) -> Result<(), UploadError> {
            Ok(())
        }
        fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region> {
            let boxes = self.sent.get(&(set, index)).filter(|_| !self.withheld.borrow().contains(&set))?;
            let Some(b) = boxes[layer as usize] else { return Some(Region::EMPTY) };
            if self.unbound.borrow().contains(&(set, layer as usize)) {
                return None;
            }
            let rect = match self.sheets.get(&set).and_then(|s| s.cell(index, layer)) {
                Some(c) => Rect { x: c.at[0] as i32, y: c.at[1] as i32, w: c.rect.w, h: c.rect.h },
                None => b,
            };
            Some(Region { texture: TextureRef(set.0), rect, at: [b.x, b.y] })
        }
        fn free(&mut self, set: SetId) {
            self.sent.retain(|&(s, _), _| s != set);
            self.freed.push(set);
        }
        fn flush(&mut self) -> FlushReport {
            FlushReport::default()
        }
        fn take_failed(&mut self) -> Vec<(SetId, UploadError)> {
            let created = |s: &mut SetId| self.plans.contains_key(s);
            self.refuse.borrow_mut().extract_if(.., created).map(|s| (s, UploadError::Device("refused".into()))).collect()
        }
    }

    fn dot(p: &mut Painter<'_>, _t: f64, o: &Opts) {
        p.px(o.num("n"), 0.0, RED);
        p.light(0.0, 0.0, 0xffff_ffff, 1.0);
    }

    fn glows(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.glowing(1.0, |p| p.px(0.0, 0.0, RED));
    }

    fn breaks(_: &mut Painter<'_>, _t: f64, _o: &Opts) {
        panic!("every frame breaks");
    }

    fn fragile(p: &mut Painter<'_>, t: f64, o: &Opts) {
        assert!(o.num("n") != 1.0, "n = 1 breaks");
        dot(p, t, o);
    }

    /// Base and Light, 4 frames at 30 fps, the pivot in the middle.
    const DOT_META: Meta = Meta {
        name: "test-dot",
        canvas: pixelfx::fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]),
        duration: 0.1,
        options: r#"{ "n": 0 }"#,
        ..Meta::DEFAULT
    };
    static DOT: Effect = Effect { meta: DOT_META, draw: Some(dot), ..Effect::EMPTY };
    static VARIED: Effect = Effect { meta: Meta { name: "test-varied", variants: 3, ..DOT_META }, draw: Some(dot), ..Effect::EMPTY };
    static LOOPING: Effect = Effect { meta: Meta { name: "test-looping", loop_: true, ..DOT_META }, draw: Some(dot), ..Effect::EMPTY };
    static ACTED: Effect = Effect { meta: Meta { name: "test-acted", actor: 1, ..DOT_META }, draw: Some(dot), ..Effect::EMPTY };
    static FREE: Effect = Effect {
        meta: Meta { name: "test-free", free_angle: true, placements: Placements::STRIP, ..DOT_META },
        draw: Some(dot),
        ..Effect::EMPTY
    };
    static GLOWS: Effect = Effect { meta: Meta { name: "test-glows", ..DOT_META }, draw: Some(glows), ..Effect::EMPTY };
    static BREAKS: Effect = Effect { meta: Meta { name: "test-breaks", ..DOT_META }, draw: Some(breaks), ..Effect::EMPTY };
    static FRAGILE: Effect = Effect { meta: Meta { name: "test-fragile", ..DOT_META }, draw: Some(fragile), ..Effect::EMPTY };

    const SET: TargetSetId = TargetSetId(0);
    const DT: f64 = 1.0 / 30.0;

    fn core() -> Core<Fake> {
        Core::new(Baker::new(BakerConfig { workers: Some(0), ..BakerConfig::default() }, Fake::default(), Route::Rd), 1.0)
    }

    fn opts(json: &str) -> Opts {
        Opts::from_json(json_parse(json).unwrap())
    }

    fn at(x: f32, y: f32) -> Placement {
        Placement::frame(Vector2::new(x, y))
    }

    /// Paints and uploads until the baker has nothing left to do (step mode), without ticking plays.
    fn bake_all(c: &mut Core<Fake>) {
        for _ in 0..1000 {
            let mut stepped = false;
            while c.baker.step() {
                stepped = true;
            }
            let r = c.baker.tick();
            let s = c.baker.stats();
            if !stepped && r.admitted_ops == 0 && s.open_bakes == 0 && s.queue_depth == 0 {
                return;
            }
        }
        panic!("the baker did not settle");
    }

    type Drawn = (TargetSetId, Layer, Rect, Vector2);

    /// One server tick; what it drew.
    fn tick(c: &mut Core<Fake>, dt: f64) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        c.tick(dt, |set, layer, _tex, src, source, _p, _group| drawn.push((set, layer, src, source.pivot())));
        drawn
    }

    fn entry<'a>(c: &'a Core<Fake>, key: &CacheKey) -> Option<&'a Entry> {
        c.baker.entry(key)
    }

    fn attachment(c: &Core<Fake>, h: Handle) -> &Attachment {
        c.attachments.get(h.index, h.generation).unwrap()
    }

    fn play_key(c: &Core<Fake>, id: PlayId) -> CacheKey {
        c.keys.get(c.plays.get(id.index, id.generation).unwrap().key).key.clone()
    }

    fn look(fx: &'static Effect, json: &str) -> EffectLook {
        EffectLook::new(fx, &opts(json), None)
    }

    // --- engine-free parts ---

    #[test]
    fn slots_make_removed_ids_stale_even_when_reused() {
        let mut s = Slots::default();
        let a = s.insert("a");
        assert_eq!(s.get(a.0, a.1), Some(&"a"));
        assert_eq!(s.remove(a.0, a.1), Some("a"));
        assert_eq!(s.get(a.0, a.1), None);
        assert_eq!(s.remove(a.0, a.1), None);
        let b = s.insert("b");
        assert_eq!(b.0, a.0, "the slot is reused");
        assert_ne!(b.1, a.1);
        assert_eq!(s.get(a.0, a.1), None);
        assert_eq!(s.get_mut(b.0, b.1), Some(&mut "b"));
        assert_eq!(s.len, 1);
        assert_eq!(s.get(7, 0), None);
    }

    #[test]
    fn variant_counter_wraps_per_look_while_held() {
        let mut v = Variants::default();
        let (a, b) = (look(&VARIED, r#"{"n":0}"#), look(&VARIED, r#"{"n":1}"#));
        assert_eq!(v.hold(&VARIED, &a), 0);
        assert_eq!([0, 1, 2].map(|_| v.next(&VARIED, &a)), [1, 2, 0]);
        assert_eq!(v.hold(&VARIED, &b), 0, "each look counts on its own");
        assert_eq!(v.hold(&VARIED, &a), 1, "a second holder shares the counter");
        v.release(&VARIED, &a);
        assert_eq!(v.next(&VARIED, &a), 2);
        v.release(&VARIED, &a);
        assert!(!v.0[&EffectId::of(&VARIED)].contains_key(&a), "the last holder took the counter with it");
        v.release(&VARIED, &b);
        assert!(v.0.is_empty());
        assert_eq!(v.hold(&DOT, &look(&DOT, "{}")), 0);
        assert_eq!(v.next(&DOT, &look(&DOT, "{}")), 0, "one variant keeps no counter");
        assert!(v.0.is_empty());
    }

    const FOUR: Timing = Timing { frames: 4, fps: 10.0, looping: false };

    fn clock_at(elapsed: f64) -> Clock {
        Clock { elapsed, started: true, ..Clock::default() }
    }

    #[test]
    fn first_tick_shows_frame_zero_then_the_clock_runs() {
        let mut c = Clock::default();
        c.advance(0.25);
        assert_eq!(c.show(&FOUR, |_| true, None), Show::Frame(0));
        c.advance(0.25);
        assert_eq!(c.show(&FOUR, |_| true, None), Show::Frame(2));
    }

    #[test]
    fn shows_the_newest_ready_frame_at_or_before_the_due_one() {
        assert_eq!(clock_at(0.25).show(&FOUR, |i| i <= 1, None), Show::Frame(1));
        assert_eq!(clock_at(0.25).show(&FOUR, |i| i == 0 || i == 2, None), Show::Frame(2));
        assert_eq!(clock_at(0.25).show(&FOUR, |i| i == 3, None), Show::Nothing, "never a frame after the due one");
        assert_eq!(clock_at(0.25).show(&FOUR, |_| false, None), Show::Nothing);
    }

    #[test]
    fn a_frame_shown_before_holds_until_a_newer_one_is_ready() {
        let mut c = clock_at(0.0);
        assert_eq!(c.show(&FOUR, |_| true, None), Show::Frame(0));
        c.advance(0.2);
        assert_eq!(c.show(&FOUR, |_| false, None), Show::Frame(0));
        c.advance(0.1);
        assert_eq!(c.show(&FOUR, |i| i == 2, None), Show::Frame(2));
    }

    #[test]
    fn non_looping_plays_end_after_their_last_frame() {
        assert_eq!(clock_at(0.39).show(&FOUR, |_| true, None), Show::Frame(3));
        assert_eq!(clock_at(0.4).show(&FOUR, |_| true, None), Show::Ended);
    }

    #[test]
    fn looping_plays_wrap_and_look_back_within_their_loop() {
        let looping = Timing { looping: true, ..FOUR };
        let mut c = clock_at(0.3);
        assert_eq!(c.show(&looping, |_| true, None), Show::Frame(3));
        c.advance(0.2);
        assert_eq!(c.show(&looping, |_| true, None), Show::Frame(1));
        c.advance(0.4);
        assert_eq!(c.show(&looping, |i| i == 3, None), Show::Nothing, "frame 3 is after the due frame 1");
    }

    #[test]
    fn skips_count_due_frames_never_ready_while_due() {
        let mut c = Clock::default();
        let mut skipped = 0;
        c.advance(0.1);
        c.show(&FOUR, |_| false, Some(&mut skipped)); // frame 0 due, not ready
        c.advance(0.05);
        c.show(&FOUR, |i| i == 0, Some(&mut skipped)); // still 0, ready now: shown while due
        c.advance(0.05);
        c.show(&FOUR, |i| i == 0, Some(&mut skipped)); // frame 1 due, not ready
        assert_eq!(skipped, 0, "a frame counts once it stops being due");
        c.advance(0.2);
        c.show(&FOUR, |i| i <= 2, Some(&mut skipped)); // frame 3 due: 1 was never ready while due
        assert_eq!(skipped, 1, "frame 2 was never due at a tick, so it does not count");
        assert_eq!(c.show(&FOUR, |i| i <= 2, Some(&mut skipped)), Show::Frame(2), "holds the newest ready frame");
        c.advance(0.1);
        assert_eq!(c.show(&FOUR, |_| true, Some(&mut skipped)), Show::Ended);
        assert_eq!(skipped, 2, "frame 3 ended without being ready");
    }

    #[test]
    fn look_switch_waits_for_frame_zero_or_a_failure() {
        let baking = State::Baking { painted: 3, uploaded: 0 };
        assert!(!switch_now(Some(&baking), false));
        assert!(switch_now(Some(&baking), true));
        assert!(!switch_now(Some(&State::Resident), false), "resident is not drawable yet");
        assert!(switch_now(Some(&State::Failed(BakeError::Panicked("x".into()))), false));
        assert!(switch_now(None, false));
    }

    #[test]
    fn placement_checks_follow_the_effect_metadata() {
        let strip = Placement::strip(Vector2::ZERO, Vector2::new(10.0, 0.0));
        assert_eq!(check(&DOT, &at(0.0, 0.0), 1.0), Ok(()));
        assert_eq!(check(&DOT, &strip, 1.0), Err(PlacementError::Unsupported));
        assert_eq!(check(&DOT, &at(0.0, 0.0).rotated(Rotation::Free(0.5)), 1.0), Err(PlacementError::FreeAngle));
        assert_eq!(check(&FREE, &at(0.0, 0.0), 1.0), Err(PlacementError::Unsupported));
        assert_eq!(check(&FREE, &Placement::strip(Vector2::ZERO, Vector2::new(5.0, 7.0)), 1.0), Ok(()));
    }

    // --- the rules over a step-mode baker ---

    #[test]
    fn attach_pins_one_variant_and_each_later_spawn_takes_the_next() {
        let mut c = core();
        let h = c.attach(&VARIED, &opts("{}"), None, SET).unwrap();
        let attached = attachment(&c, h).current.clone();
        assert_eq!(attached.variant, 0);
        assert_eq!(entry(&c, &attached).unwrap().pins, 1);
        let plays: Vec<PlayId> = (0..4).map(|_| c.spawn(h, at(0.0, 0.0)).unwrap()).collect();
        let variants: Vec<u8> = plays.iter().map(|&p| play_key(&c, p).variant).collect();
        assert_eq!(variants, [0, 1, 2, 0], "the first spawn uses the attachment's variant");
        assert_eq!(entry(&c, &attached).unwrap().pins, 3, "the attachment and two plays");
        let second = c.attach(&VARIED, &opts("{}"), None, SET).unwrap();
        assert_eq!(attachment(&c, second).current.variant, 1, "the counter is shared by the look");
    }

    #[test]
    fn set_look_keeps_the_old_look_until_the_new_first_frame_is_ready() {
        let mut c = core();
        let h = c.attach(&DOT, &opts(r#"{"n":0}"#), None, SET).unwrap();
        bake_all(&mut c);
        let old = attachment(&c, h).current.clone();
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        let new = attachment(&c, h).pending.clone().unwrap();
        assert_eq!(c.baker.stats().look_changes, 1);

        let early = c.spawn(h, at(0.0, 0.0)).unwrap();
        assert_eq!(play_key(&c, early), old, "a spawn before the new frame 0 keeps the old look");
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).current, old, "nothing painted yet");
        assert_eq!(entry(&c, &old).unwrap().pins, 2);

        assert!(c.baker.step()); // frame 0 of the new look
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).current, new);
        assert!(attachment(&c, h).pending.is_none());
        assert_eq!(entry(&c, &old).unwrap().pins, 1, "only the early play holds the old look");
        let late = c.spawn(h, at(0.0, 0.0)).unwrap();
        assert_eq!(play_key(&c, late), new);
    }

    #[test]
    fn setting_the_shown_look_again_drops_the_pending_one() {
        let mut c = core();
        let h = c.attach(&DOT, &opts(r#"{"n":0}"#), None, SET).unwrap();
        bake_all(&mut c);
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        let pending = attachment(&c, h).pending.clone().unwrap();
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        assert_eq!(attachment(&c, h).pending.as_ref(), Some(&pending), "the same look again changes nothing");
        c.set_look(h, &opts(r#"{"n":0}"#)).unwrap();
        assert!(attachment(&c, h).pending.is_none());
        assert!(entry(&c, &pending).is_none(), "its bake was cancelled");
        assert_eq!(c.baker.stats().wasted_bakes, 1);
        tick(&mut c, 0.0);
        assert!(c.switching.is_empty());
    }

    #[test]
    fn plays_draw_each_layer_at_the_pivot_and_unpin_when_they_end() {
        let mut c = core();
        let h = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let key = attachment(&c, h).current.clone();
        let sheet = c.baker.sheet(&key).unwrap().clone();
        let p = c.spawn(h, at(10.0, 20.0)).unwrap();
        assert_eq!(entry(&c, &key).unwrap().pins, 2);
        let mut frames = 0;
        for frame in 0..4 {
            let drawn = tick(&mut c, DT);
            assert_eq!(drawn.iter().map(|d| d.1).collect::<Vec<_>>(), [Layer::Base, Layer::Light]);
            for (set, layer, src, pivot) in drawn {
                assert_eq!(set, SET);
                let cell = sheet.cell(frame, layer).unwrap().rect;
                assert_eq!((src.w, src.h), (cell.w, cell.h), "only the frame's drawn box");
                assert_eq!(pivot, Vector2::new((4 - cell.x) as f32, (4 - cell.y) as f32));
            }
            assert_eq!(sheet.cell(frame, Layer::Base).unwrap().rect, Rect { x: 4, y: 4, w: 1, h: 1 }, "the red pixel");
            frames += 1;
        }
        assert_eq!(frames, 4);
        assert!(tick(&mut c, DT).is_empty(), "ended after its last frame");
        assert_eq!(c.stats().plays, 0);
        assert_eq!(entry(&c, &key).unwrap().pins, 1, "the play's pin went");
        assert!(c.keys.ids.is_empty());
        assert_eq!(c.place(p, at(0.0, 0.0)), Ok(()), "a stale play is ignored");
        c.stop(p);
        assert_eq!(c.stats().skipped_frames, 0);
    }

    /// Frames 1 and 2 draw on Front only; frames 0 and 3 draw on no layer.
    fn blink(p: &mut Painter<'_>, t: f64, _o: &Opts) {
        if (0.03..0.08).contains(&t) {
            p.on(Layer::Front);
            p.px(0.0, 0.0, RED);
        }
    }
    static BLINK: Effect = Effect { meta: Meta { name: "test-blink", ..DOT_META }, draw: Some(blink), ..Effect::EMPTY };

    #[test]
    fn a_frame_drawing_on_no_layer_is_ready_once_sent_and_each_frame_draws_only_the_layers_it_has() {
        let mut c = core();
        let h = c.attach(&BLINK, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let key = attachment(&c, h).current.clone();
        assert!(drawable(&c.baker, &key, 0), "empty on every layer");
        c.spawn(h, at(0.0, 0.0)).unwrap();
        let layers: Vec<Vec<Layer>> = (0..4).map(|_| tick(&mut c, DT).iter().map(|d| d.1).collect()).collect();
        assert_eq!(layers, [vec![], vec![Layer::Front], vec![Layer::Front], vec![]]);
        assert_eq!(c.stats().skipped_frames, 0);
    }

    #[test]
    fn looping_plays_run_until_stopped() {
        let mut c = core();
        let h = c.attach(&LOOPING, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let p = c.spawn(h, at(0.0, 0.0)).unwrap();
        for _ in 0..20 {
            assert!(!tick(&mut c, DT).is_empty());
        }
        c.stop(p);
        assert!(tick(&mut c, DT).is_empty());
        assert_eq!(entry(&c, &attachment(&c, h).current).unwrap().pins, 1);
    }

    #[test]
    fn frames_not_baked_yet_are_skipped_and_counted() {
        let mut c = core();
        let h = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        c.spawn(h, at(0.0, 0.0)).unwrap();
        assert!(tick(&mut c, DT).is_empty(), "nothing painted yet");
        assert!(tick(&mut c, DT).is_empty());
        let s = c.stats();
        assert_eq!((s.skipped_frames, s.skipped_short_frames), (1, 1), "frame 0 passed unpainted");
        bake_all(&mut c);
        assert_eq!(tick(&mut c, DT).len(), 2, "frame 2 is drawn once painted");
    }

    #[test]
    fn a_failed_look_draws_nothing_and_its_plays_still_end() {
        let mut c = core();
        let h = c.attach(&BREAKS, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let key = attachment(&c, h).current.clone();
        assert!(matches!(entry(&c, &key).unwrap().state, State::Failed(_)));
        c.spawn(h, at(0.0, 0.0)).unwrap();
        for _ in 0..10 {
            assert!(tick(&mut c, DT).is_empty());
        }
        let s = c.stats();
        assert_eq!((s.plays, s.skipped_frames), (0, 0));
    }

    #[test]
    fn a_look_that_fails_while_switching_replaces_the_old_one() {
        let mut c = core();
        let h = c.attach(&FRAGILE, &opts(r#"{"n":0}"#), None, SET).unwrap();
        bake_all(&mut c);
        let old = attachment(&c, h).current.clone();
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        let failed = attachment(&c, h).pending.clone().unwrap();
        bake_all(&mut c);
        assert!(matches!(entry(&c, &failed).unwrap().state, State::Failed(_)));
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).current, failed, "no fallback to the old look");
        assert_eq!(entry(&c, &old).unwrap().pins, 0);
        c.spawn(h, at(0.0, 0.0)).unwrap();
        assert!(tick(&mut c, DT).is_empty(), "spawns on the failed look draw nothing");
    }

    #[test]
    fn stale_handles_are_ignored_except_by_spawn() {
        let mut c = core();
        let h = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        let key = attachment(&c, h).current.clone();
        c.detach(h);
        assert!(entry(&c, &key).is_none(), "its only pin went, so its bake was cancelled");
        assert_eq!(c.spawn(h, at(0.0, 0.0)), Err(PlacementError::StaleHandle));
        assert_eq!(c.set_look(h, &opts(r#"{"n":2}"#)), Ok(()));
        c.detach(h);
        let again = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        assert_eq!(again.index, h.index);
        assert_eq!(c.spawn(h, at(0.0, 0.0)), Err(PlacementError::StaleHandle), "a reused slot keeps old handles stale");
        assert!(c.spawn(again, at(0.0, 0.0)).is_ok());
        assert_eq!(c.stats().attachments, 1);
    }

    #[test]
    fn detach_keeps_live_plays_running() {
        let mut c = core();
        let h = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let key = attachment(&c, h).current.clone();
        c.spawn(h, at(0.0, 0.0)).unwrap();
        c.detach(h);
        assert_eq!(entry(&c, &key).unwrap().pins, 1);
        assert_eq!(tick(&mut c, DT).len(), 2);
    }

    #[test]
    fn spawn_and_place_validate_the_placement() {
        let mut c = core();
        let h = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        let strip = Placement::strip(Vector2::ZERO, Vector2::new(10.0, 0.0));
        assert_eq!(c.spawn(h, strip), Err(PlacementError::Unsupported));
        assert_eq!(c.spawn(h, at(0.0, 0.0).rotated(Rotation::Free(1.0))), Err(PlacementError::FreeAngle));
        assert!(attachment(&c, h).fresh, "a refused spawn takes no variant");
        let p = c.spawn(h, at(1.0, 2.0)).unwrap();
        assert_eq!(c.place(p, at(0.0, 0.0).rotated(Rotation::Quarter(4))), Err(PlacementError::Unsupported));
        let moved = at(5.0, 6.0).mirrored().modulated(Color::RED);
        assert_eq!(c.place(p, moved), Ok(()));
        assert_eq!(c.plays.get(p.index, p.generation).unwrap().placement, moved);
    }

    fn body(id: u32) -> Shape {
        let mask = Mask { w: 2, h: 2, data: vec![1; 4] };
        Shape { id: ShapeId(id), actor: Arc::new(Actor::from_mask(mask, [1.0, 2.0], None)) }
    }

    #[test]
    fn effects_with_an_actor_need_a_shape() {
        let mut c = core();
        assert_eq!(c.attach(&ACTED, &opts("{}"), None, SET).err(), Some(AttachError::NeedsShape));
        assert_eq!(c.baker.stats().misses, 0, "no bake started");
        let h = c.attach(&ACTED, &opts("{}"), Some(body(7)), SET).unwrap();
        assert_eq!(attachment(&c, h).current.look.shape().map(|s| s.id), Some(ShapeId(7)));
        assert_eq!(c.set_look(h, &opts(r#"{"n":1}"#)), Ok(()), "set_look keeps the shape");
        assert_eq!(attachment(&c, h).pending.as_ref().and_then(|k| k.look.shape()).map(|s| s.id), Some(ShapeId(7)));
    }

    #[test]
    fn set_look_to_a_drawable_look_switches_at_once() {
        let mut c = core();
        let shown = c.attach(&DOT, &opts(r#"{"n":1}"#), None, SET).unwrap();
        let h = c.attach(&DOT, &opts(r#"{"n":0}"#), None, SET).unwrap();
        bake_all(&mut c);
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        let target = attachment(&c, shown).current.clone();
        assert!(attachment(&c, h).pending.is_none());
        assert_eq!(attachment(&c, h).current, target);
        let p = c.spawn(h, at(0.0, 0.0)).unwrap();
        assert_eq!(play_key(&c, p), target, "a spawn right after uses the new look");
        assert_eq!(c.baker.stats().look_changes, 1);
        assert_eq!(c.baker.stats().wasted_bakes, 0);
    }

    #[test]
    fn the_look_switch_waits_until_frame_zero_is_drawable() {
        let mut c = core();
        let h = c.attach(&DOT, &opts(r#"{"n":0}"#), None, SET).unwrap();
        bake_all(&mut c);
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        let new = attachment(&c, h).pending.clone().unwrap();
        let set = entry(&c, &new).unwrap().set;
        c.baker.uploader().withheld.borrow_mut().insert(set);
        bake_all(&mut c);
        assert!(c.baker.frame_ready(&new, 0));
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).pending.as_ref(), Some(&new), "sent but not drawable yet");
        c.baker.uploader().withheld.borrow_mut().clear();
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).current, new);
    }

    #[test]
    fn the_look_switch_and_plays_wait_for_every_layer_of_frame_zero() {
        for unbound in [Layer::Base, Layer::Light] {
            let mut c = core();
            let h = c.attach(&DOT, &opts(r#"{"n":0}"#), None, SET).unwrap();
            bake_all(&mut c);
            c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
            let new = attachment(&c, h).pending.clone().unwrap();
            let set = entry(&c, &new).unwrap().set;
            c.baker.uploader().unbound.borrow_mut().insert((set, unbound as usize));
            bake_all(&mut c);
            tick(&mut c, 0.0);
            assert_eq!(attachment(&c, h).pending.as_ref(), Some(&new), "{unbound:?} is not bound: the old look stays");
            c.baker.uploader().unbound.borrow_mut().clear();
            tick(&mut c, 0.0);
            assert_eq!(attachment(&c, h).current, new);

            c.spawn(h, at(0.0, 0.0)).unwrap();
            c.baker.uploader().unbound.borrow_mut().insert((set, unbound as usize));
            assert!(tick(&mut c, 0.0).is_empty(), "a frame with {unbound:?} unbound is not shown on its other layers either");
            c.baker.uploader().unbound.borrow_mut().clear();
            let layers: Vec<Layer> = tick(&mut c, 0.0).iter().map(|d| d.1).collect();
            assert_eq!(layers, [Layer::Base, Layer::Light]);
        }
    }

    #[test]
    fn a_look_no_attachment_holds_drops_its_variant_counter() {
        let mut c = core();
        let held = |c: &Core<Fake>| c.variants.0.get(&EffectId::of(&VARIED)).map_or(0, HashMap::len);
        let h = c.attach(&VARIED, &opts(r#"{"n":0}"#), None, SET).unwrap();
        let other = c.attach(&VARIED, &opts(r#"{"n":0}"#), None, SET).unwrap();
        assert_eq!(attachment(&c, other).current.variant, 1);
        c.set_look(h, &opts(r#"{"n":1}"#)).unwrap();
        assert_eq!(held(&c), 2, "a pending look holds its counter");
        bake_all(&mut c);
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).current.look, look(&VARIED, r#"{"n":1}"#));
        assert_eq!(held(&c), 2, "{{n:0}} is still the look of `other`");
        c.detach(other);
        assert_eq!(held(&c), 1);
        c.detach(h);
        assert!(c.variants.0.is_empty());
        let again = c.attach(&VARIED, &opts(r#"{"n":0}"#), None, SET).unwrap();
        assert_eq!(attachment(&c, again).current.variant, 0, "a fresh counter");
    }

    #[test]
    fn layers_draw_plays_in_spawn_order() {
        let mut c = core();
        let h = c.attach(&LOOPING, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let first = c.spawn(h, at(1.0, 0.0)).unwrap();
        c.spawn(h, at(2.0, 0.0)).unwrap();
        c.stop(first);
        let third = c.spawn(h, at(3.0, 0.0)).unwrap();
        assert_eq!(third.index, first.index, "the third play reuses the first one's slot");
        let mut order = Vec::new();
        c.tick(DT, |_, layer, _, _, _, p, _| {
            if layer == Layer::Base {
                order.push(p.pos.x);
            }
        });
        assert_eq!(order, [2.0, 3.0]);
    }

    #[test]
    fn a_plays_emit_scale_reaches_the_draw_and_follows_place() {
        let mut c = core();
        let h = c.attach(&LOOPING, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let plain = c.spawn(h, at(1.0, 0.0)).unwrap();
        let dark = c.spawn(h, at(2.0, 0.0).emit_scaled(0.0)).unwrap();
        c.spawn(h, at(3.0, 0.0).emit_scaled(3.0)).unwrap();
        let scales = |c: &mut Core<Fake>| {
            let mut seen = Vec::new();
            c.tick(DT, |_, layer, _, _, _, p, _| {
                if layer == Layer::Base {
                    seen.push((p.pos.x, p.emit_scale));
                }
            });
            seen
        };
        assert_eq!(scales(&mut c), [(1.0, None), (2.0, Some(0.0)), (3.0, Some(3.0))], "the server default for a play without its own");
        c.place(dark, at(2.0, 0.0).emit_scaled(6.0)).unwrap();
        c.place(plain, at(1.0, 0.0)).unwrap();
        assert_eq!(scales(&mut c), [(1.0, None), (2.0, Some(6.0)), (3.0, Some(3.0))]);
    }

    #[test]
    fn an_emitting_look_counts_its_r8_pages_as_resident_and_a_look_without_emission_has_none() {
        let mut c = core();
        let plain = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let sheet = c.baker.sheet(&attachment(&c, plain).current.clone()).unwrap().clone();
        assert!(sheet.pages.iter().all(|p| p.format == PageFormat::Rgba8));
        assert_eq!(c.stats().baker.resident_bytes, sheet.bytes() as u64);

        let glow = c.attach(&GLOWS, &opts("{}"), None, SET).unwrap();
        bake_all(&mut c);
        let sheet = c.baker.sheet(&attachment(&c, glow).current.clone()).unwrap().clone();
        let formats: Vec<_> = sheet.pages.iter().map(|p| p.format).collect();
        assert_eq!(formats, [PageFormat::Rgba8, PageFormat::R8]);
        assert_eq!(sheet.pages[1].bytes() * 4, sheet.pages[0].bytes(), "a byte a pixel against four");
        let all: usize = c.baker.sheet(&attachment(&c, plain).current.clone()).unwrap().bytes() + sheet.bytes();
        assert_eq!(c.stats().baker.resident_bytes, all as u64, "the emission page is resident bytes");
    }

    #[test]
    fn set_shape_changes_the_shape_and_keeps_the_options() {
        let mut c = core();
        let h = c.attach(&ACTED, &opts(r#"{"n":1}"#), Some(body(7)), SET).unwrap();
        bake_all(&mut c);
        let old = attachment(&c, h).current.clone();
        assert_eq!(c.set_shape(h, None), Err(AttachError::NeedsShape));
        assert_eq!(c.set_shape(h, Some(body(7))), Ok(()));
        assert!(attachment(&c, h).pending.is_none(), "the same shape changes nothing");
        assert_eq!(c.baker.stats().look_changes, 0);

        c.set_shape(h, Some(body(8))).unwrap();
        let new = attachment(&c, h).pending.clone().expect("waits for its frame 0");
        assert_eq!(new.look.shape().map(|s| s.id), Some(ShapeId(8)));
        assert_eq!(new.look.get("n"), old.look.get("n"));
        assert_eq!(attachment(&c, h).current, old, "the old shape draws until then");
        let early = c.spawn(h, at(0.0, 0.0)).unwrap();
        assert_eq!(play_key(&c, early), old);

        c.set_look(h, &opts(r#"{"n":2}"#)).unwrap();
        let latest = attachment(&c, h).pending.clone().unwrap();
        assert_eq!(latest.look.shape().map(|s| s.id), Some(ShapeId(8)), "set_look keeps the shape asked for last");
        bake_all(&mut c);
        tick(&mut c, 0.0);
        assert_eq!(attachment(&c, h).current, latest);
        let late = c.spawn(h, at(0.0, 0.0)).unwrap();
        assert_eq!(play_key(&c, late).look.shape().map(|s| s.id), Some(ShapeId(8)));

        c.detach(h);
        assert_eq!(c.set_shape(h, None), Ok(()), "a stale handle is ignored");
    }

    #[test]
    fn set_shape_to_a_drawable_look_switches_at_once() {
        let mut c = core();
        let other = c.attach(&ACTED, &opts("{}"), Some(body(8)), SET).unwrap();
        let h = c.attach(&ACTED, &opts("{}"), Some(body(7)), SET).unwrap();
        bake_all(&mut c);
        c.set_shape(h, Some(body(8))).unwrap();
        assert_eq!(attachment(&c, h).current, attachment(&c, other).current);
        assert!(attachment(&c, h).pending.is_none());
    }

    #[test]
    fn a_set_the_uploader_refuses_fails_its_look() {
        let mut c = core();
        let h = c.attach(&DOT, &opts("{}"), None, SET).unwrap();
        let key = attachment(&c, h).current.clone();
        let set = entry(&c, &key).unwrap().set;
        c.spawn(h, at(0.0, 0.0)).unwrap();
        c.baker.uploader().refuse.borrow_mut().push(set);
        bake_all(&mut c);
        assert!(matches!(entry(&c, &key).unwrap().state, State::Failed(BakeError::Upload(_))));
        assert!(c.baker.uploader().freed.contains(&set));
        assert!(tick(&mut c, DT).is_empty(), "its plays draw nothing");
    }
}
