//! The RenderingDevice upload route (Forward+, Mobile).
//!
//! Every RenderingDevice call is an owned [`Op`] queued on the main thread; `flush` hands the game frame's ops to the
//! render thread as one batch through `RenderingServer::call_on_render_thread`, because Godot rejects RenderingDevice
//! calls from the main thread when rendering runs on its own thread. Texture RIDs come back through [`Slot`]s. A
//! drawable texture's RenderingServer texture is made next to its device texture on the render thread
//! (`texture_rd_create`), so the main thread never waits for the render thread: a `Texture2Drd` made on the main thread
//! took up to 5.5 ms each under `--render-thread separate`, because fetching its RID synchronises with the render
//! thread.
//!
//! A set streams into a canvas: one texture per layer holding every frame uncropped, made when the first frame
//! draws on that layer, filled through a scratch texture of one frame (`texture_update` into the scratch,
//! `texture_copy` into the frame's cell), so no upload is larger than a frame; a layer a frame draws nothing on is
//! not uploaded. Once complete, each page of the packed sheet is a new texture filled by GPU copies of the frames'
//! drawn boxes from the canvas; when every page is bound the canvas is freed.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use godot::builtin::{Callable, PackedByteArray, Rid, RustCallable, Variant, Vector3};
use godot::classes::rendering_device::{DataFormat, Limit, TextureType, TextureUsageBits};
use godot::classes::{RdTextureFormat, RdTextureView, RenderingDevice, RenderingServer};
use godot::obj::{Gd, NewGd, Singleton};
use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{
    FlushReport, LayerPixels, PageLayout, Plan, Region, SetId, SheetLayout, TextureRef, UploadError, Uploader, free_later,
};

use crate::sheet::{Retired, canvas_grid, cell_rect, cropped};

/// A texture RID made by an op that runs later on the render thread; 0 until then, [`REFUSED`] if the device refused
/// to make it.
pub type Slot = Arc<AtomicU64>;

/// What a [`Slot`] holds when the render thread could not make its texture. No RID has this value.
pub const REFUSED: u64 = u64::MAX;

/// The RID in `slot`; invalid until it is made or when it was refused.
fn rid(slot: &Slot) -> Rid {
    match slot.load(Ordering::Acquire) {
        REFUSED => Rid::Invalid,
        raw => Rid::new(raw),
    }
}

/// The largest finished-sheet page one `page` call creates.
pub const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

/// What a texture is for; picks its usage bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Usage {
    /// Streams every frame of a layer: copied into, sampled while streaming, copied from into pages.
    Canvas,
    /// One frame on its way into the canvas: updated from the CPU, copied from.
    Scratch,
    /// A finished-sheet page: copied into, sampled.
    Page,
}

impl Usage {
    fn bits(self) -> TextureUsageBits {
        match self {
            Usage::Canvas => {
                TextureUsageBits::SAMPLING_BIT | TextureUsageBits::CAN_COPY_TO_BIT | TextureUsageBits::CAN_COPY_FROM_BIT
            }
            Usage::Scratch => TextureUsageBits::CAN_UPDATE_BIT | TextureUsageBits::CAN_COPY_FROM_BIT,
            Usage::Page => TextureUsageBits::SAMPLING_BIT | TextureUsageBits::CAN_COPY_TO_BIT,
        }
    }
}

/// One RenderingDevice call, run on the render thread in queue order.
#[derive(Debug)]
pub enum Op {
    /// An RGBA8 texture of `w`×`h`; its RID goes into `slot`. With `drawable`, a RenderingServer texture over it too
    /// (`texture_rd_create`), its RID into `drawable`.
    Create { slot: Slot, drawable: Option<Slot>, w: u32, h: u32, usage: Usage },
    /// The whole texture's pixels (RGBA8, `w * h * 4` bytes).
    Update { slot: Slot, bytes: Arc<[u8]> },
    /// `rect` of `src` to `to` (top-left) in `dst`.
    Copy { src: Slot, dst: Slot, rect: Rect, to: [i32; 2] },
    /// The RenderingServer texture in `drawable` (if any), then the device texture in `slot`.
    Free { slot: Slot, drawable: Option<Slot> },
}

impl Op {
    /// The bytes it copies from CPU memory, the only work the batch timer sees grow with size: an `Update`'s pixel
    /// bytes; 0 for the rest (texture creation without data and GPU copies cost the render thread next to nothing).
    pub fn uploaded(&self) -> usize {
        match self {
            Op::Update { bytes, .. } => bytes.len(),
            Op::Create { .. } | Op::Copy { .. } | Op::Free { .. } => 0,
        }
    }

    /// Runs the call; an `Update` copies its pixels through `upload`, one buffer the whole batch reuses, and hands
    /// them back for the caller to free off this thread. A texture the device refused stores [`REFUSED`] in its slots
    /// (the main thread reports its set failed), and ops on it are skipped.
    fn run(self, device: &mut Gd<RenderingDevice>, view: &Gd<RdTextureView>, upload: &mut PackedByteArray) -> Option<Arc<[u8]>> {
        match self {
            Op::Create { slot, drawable, w, h, usage } => {
                let mut format = RdTextureFormat::new_gd();
                format.set_format(DataFormat::R8G8B8A8_UNORM);
                format.set_texture_type(TextureType::TYPE_2D);
                format.set_width(w);
                format.set_height(h);
                format.set_usage_bits(usage.bits());
                let created = device.texture_create(&format, view);
                let raw = |rid: Rid| if rid.is_valid() { rid.to_u64() } else { REFUSED };
                if let Some(drawable) = drawable {
                    let texture = if created.is_valid() { RenderingServer::singleton().texture_rd_create(created) } else { Rid::Invalid };
                    drawable.store(raw(texture), Ordering::Release);
                }
                slot.store(raw(created), Ordering::Release);
            }
            Op::Update { slot, bytes } => {
                let texture = rid(&slot);
                if texture.is_valid() {
                    upload.resize(bytes.len());
                    upload.as_mut_slice().copy_from_slice(&bytes);
                    device.texture_update(texture, 0, upload);
                }
                return Some(bytes);
            }
            Op::Copy { src, dst, rect, to } => {
                let (src, dst) = (rid(&src), rid(&dst));
                if src.is_valid() && dst.is_valid() {
                    let from = Vector3::new(rect.x as f32, rect.y as f32, 0.0);
                    let to = Vector3::new(to[0] as f32, to[1] as f32, 0.0);
                    let size = Vector3::new(rect.w as f32, rect.h as f32, 1.0);
                    device.texture_copy(src, dst, from, to, size, 0, 0, 0, 0);
                }
            }
            Op::Free { slot, drawable } => {
                if let Some(drawable) = drawable
                    && let texture = rid(&drawable)
                    && texture.is_valid()
                {
                    RenderingServer::singleton().free_rid(texture);
                }
                // Freeing the RenderingServer texture may have taken the device texture with it.
                let texture = rid(&slot);
                if texture.is_valid() && device.texture_is_valid(texture) {
                    device.free_rid(texture);
                }
            }
        }
        None
    }
}

/// The render-thread time and bytes of the batches finished since it was last taken, packed in one atomic so the
/// two always match: high 32 bits the `f32` ms, low 32 bits the bytes (saturating).
#[derive(Clone, Debug, Default)]
pub struct BatchTiming(Arc<AtomicU64>);

impl BatchTiming {
    /// A batch finished: adds its time and bytes.
    pub fn add(&self, ms: f64, bytes: usize) {
        self.0.update(Ordering::AcqRel, Ordering::Acquire, |packed| {
            let (old_ms, old_bytes) = unpack(packed);
            pack(old_ms + ms, old_bytes.saturating_add(bytes))
        });
    }

    /// The time and bytes added since the last `take`; `None` if no batch finished.
    pub fn take(&self) -> Option<(f64, usize)> {
        match self.0.swap(0, Ordering::AcqRel) {
            0 => None,
            packed => Some(unpack(packed)),
        }
    }
}

fn pack(ms: f64, bytes: usize) -> u64 {
    (u64::from((ms as f32).to_bits()) << 32) | bytes.min(u32::MAX as usize) as u64
}

fn unpack(packed: u64) -> (f64, usize) {
    (f64::from(f32::from_bits((packed >> 32) as u32)), (packed & u64::from(u32::MAX)) as usize)
}

/// One game frame's ops, run on the render thread in one call; times itself. `bytes` is what its ops upload
/// ([`Op::uploaded`]).
struct Batch {
    ops: Mutex<Vec<Op>>,
    bytes: usize,
    timing: BatchTiming,
}

impl PartialEq for Batch {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Batch {}

impl Hash for Batch {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self, state);
    }
}

impl fmt::Display for Batch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("pixelfx-upload-batch")
    }
}

impl RustCallable for Batch {
    /// Runs the ops, then hands the frame pixels to `free_later`: freeing a worker-allocated buffer here costs up to
    /// milliseconds (see `pixelfx_baker::reclaim`).
    fn invoke(&mut self, _args: &[&Variant]) -> Variant {
        let started = Instant::now();
        let ops = std::mem::take(&mut *self.ops.lock().unwrap_or_else(|e| e.into_inner()));
        let mut sent = Vec::with_capacity(ops.len());
        if let Some(mut device) = RenderingServer::singleton().get_rendering_device() {
            let view = RdTextureView::new_gd();
            let mut upload = PackedByteArray::new();
            sent.extend(ops.into_iter().filter_map(|op| op.run(&mut device, &view, &mut upload)));
        }
        free_later(sent);
        let ms = started.elapsed().as_secs_f64() * 1e3;
        self.timing.add(ms, self.bytes);
        Variant::nil()
    }
}

/// A drawable texture: the device texture in `slot` and the RenderingServer texture over it in `drawable`, which
/// canvas items draw; both made by one `Create` on the render thread.
struct Texture {
    slot: Slot,
    drawable: Slot,
    bound: bool,
}

impl Texture {
    /// Queues the creation of both textures.
    fn new(ops: &mut Vec<Op>, size: [u32; 2], usage: Usage) -> Texture {
        let (slot, drawable) = (Slot::default(), Slot::default());
        ops.push(Op::Create { slot: slot.clone(), drawable: Some(drawable.clone()), w: size[0], h: size[1], usage });
        Texture { slot, drawable, bound: false }
    }

    /// Whether the render thread made the textures, canvas items may draw it from then on; `None` if the device
    /// refused either.
    fn bind(&mut self) -> Option<bool> {
        if !self.bound {
            match self.drawable.load(Ordering::Acquire) {
                REFUSED => return None,
                0 => {}
                _ => self.bound = true,
            }
        }
        Some(self.bound)
    }

    fn reference(&self) -> TextureRef {
        TextureRef(self.drawable.load(Ordering::Acquire))
    }

    /// Queues freeing both, the RenderingServer texture first.
    fn free(self, ops: &mut Vec<Op>) {
        ops.push(Op::Free { slot: self.slot, drawable: Some(self.drawable) });
    }
}

/// The textures of one layer set, indexed by `Layer as usize`.
type Layers = [Option<Texture>; 4];

/// The uncropped streaming textures of a set, one per layer a frame has drawn on so far, and the scratch its frames
/// pass through.
struct Canvas {
    grid: PageLayout,
    textures: Layers,
    scratch: Option<Slot>,
}

struct Set {
    size: [u32; 2],
    canvas: Option<Canvas>,
    /// Per frame that reached the canvas: its drawn box per layer (indexed by `Layer as usize`).
    sent: Vec<Option<[Option<Rect>; 4]>>,
    sheet: Option<Arc<SheetLayout>>,
    /// Per sheet page, once `page` created it.
    pages: Vec<Option<Texture>>,
    /// The device refused one of its textures: it draws nothing and queues no more work.
    refused: bool,
}

/// The RenderingDevice uploader. Main thread only.
pub struct RdUploader {
    max_texture_size: u32,
    sets: HashMap<SetId, Set>,
    ops: Vec<Op>,
    /// Sets with textures created but not bound yet.
    binding: Vec<SetId>,
    retired: Retired<Texture>,
    timing: BatchTiming,
    /// Sets with a refused texture, for `take_failed`.
    failed: Vec<(SetId, UploadError)>,
}

impl RdUploader {
    /// The uploader for the current renderer; `None` without a RenderingDevice (Compatibility). Reads the device's
    /// largest 2D texture side once.
    pub fn new() -> Option<RdUploader> {
        let device = RenderingServer::singleton().get_rendering_device()?;
        let max_texture_size = device.limit_get(Limit::MAX_TEXTURE_SIZE_2D).min(u64::from(u32::MAX)) as u32;
        Some(RdUploader {
            max_texture_size,
            sets: HashMap::new(),
            ops: Vec::new(),
            binding: Vec::new(),
            retired: Retired::default(),
            timing: BatchTiming::default(),
            failed: Vec::new(),
        })
    }

    fn mark_binding(&mut self, set: SetId) {
        if !self.binding.contains(&set) {
            self.binding.push(set);
        }
    }

    /// Starts a flush: queues the frees now due, and takes the game frame's ops.
    fn next_batch(&mut self) -> Vec<Op> {
        for texture in self.retired.due() {
            texture.free(&mut self.ops);
        }
        std::mem::take(&mut self.ops)
    }

    /// Binds what the render thread created and notes sets with a refused texture for `take_failed`.
    fn bind_created(&mut self) {
        let (sets, retired, failed) = (&mut self.sets, &mut self.retired, &mut self.failed);
        self.binding.retain(|&id| {
            let Some(s) = sets.get_mut(&id) else { return false };
            Self::bind(s, retired).unwrap_or_else(|| {
                s.refused = true;
                failed.push((id, UploadError::Device(format!("the RenderingDevice refused a texture of {id:?}"))));
                false
            })
        });
    }

    /// Binds what the render thread created; once every page of a completed set is bound, its canvas is rebound away
    /// and freed by the next flush. Returns whether `set` still waits for a binding; `None` once the device refused
    /// one of its textures (the canvas, its scratch or a page).
    fn bind(set: &mut Set, retired: &mut Retired<Texture>) -> Option<bool> {
        let mut waiting = false;
        if let Some(canvas) = &mut set.canvas {
            for texture in canvas.textures.iter_mut().flatten() {
                waiting |= !texture.bind()?;
            }
            // The scratch is made in `create`'s batch, before any canvas texture; frames reach the canvas only through it.
            match canvas.scratch.as_ref().map(|s| s.load(Ordering::Acquire)) {
                Some(REFUSED) => return None,
                Some(0) => waiting = true,
                _ => {}
            }
        }
        for page in set.pages.iter_mut().flatten() {
            // Binds every texture that is ready, not just up to the first that is not.
            waiting |= !page.bind()?;
        }
        if set.sheet.is_some() && set.pages.iter().all(|p| p.as_ref().is_some_and(|p| p.bound)) {
            if let Some(canvas) = set.canvas.take() {
                canvas.textures.into_iter().flatten().for_each(|t| retired.rebound(t));
            }
            waiting = false;
        }
        Some(waiting)
    }
}

impl Uploader for RdUploader {
    fn needs_cpu_atlas(&self) -> bool {
        false
    }

    fn max_texture_size(&self) -> u32 {
        self.max_texture_size
    }

    fn max_page_bytes(&self) -> usize {
        MAX_PAGE_BYTES
    }

    /// The scratch, the one texture `create` makes. The canvas's layer textures are made later by `frame`, only for the
    /// layers a frame draws on, and charge nothing: creating a texture without data costs the render thread next to
    /// nothing (Stage 5 §4.2).
    fn create_bytes(&self, plan: &Plan) -> usize {
        match canvas_grid(plan.frames, plan.size, self.max_texture_size) {
            Ok(Some(_)) => plan.size[0] as usize * plan.size[1] as usize * 4,
            Ok(None) | Err(_) => 0,
        }
    }

    /// Queues the scratch; the canvas's layer textures come with the frames that first draw on them (`frame`). The
    /// canvas is not cleared: `frame` writes a cell whole before `region` returns it or `page` copies from it, and no
    /// other cell is ever read.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        let canvas = match canvas_grid(plan.frames, plan.size, self.max_texture_size)? {
            None => None,
            Some(grid) => {
                let scratch = Slot::default();
                self.ops.push(Op::Create { slot: scratch.clone(), drawable: None, w: plan.size[0], h: plan.size[1], usage: Usage::Scratch });
                Some(Canvas { grid, textures: Default::default(), scratch: Some(scratch) })
            }
        };
        let s = Set { size: plan.size, canvas, sent: vec![None; plan.frames], sheet: None, pages: Vec::new(), refused: false };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        self.mark_binding(set);
        Ok(())
    }

    /// Per layer with a drawn box: the frame into the scratch, then the scratch into the frame's canvas cell; the
    /// first frame to draw on a layer queues that layer's canvas texture before its copy. `layers` goes to
    /// `free_later` whole, the `Vec` too: a worker allocated it, and a chunk of a worker's malloc arena freed here
    /// would come back from this thread's cache for its own small allocations, which then wait on that arena's lock
    /// while the worker trims the arena.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return free_later(layers) };
        let Some(canvas) = s.canvas.as_mut() else { return free_later(layers) };
        let Some(scratch) = canvas.scratch.clone() else { return free_later(layers) };
        let cell = cell_rect(index, canvas.grid.cols, s.size);
        let canvas_size = canvas.grid.size(s.size);
        let mut boxes = [None; 4];
        let mut created = false;
        for pixels in &layers {
            let Some(drawn) = pixels.drawn else { continue };
            boxes[pixels.layer as usize] = Some(drawn);
            let ops = &mut self.ops;
            created |= canvas.textures[pixels.layer as usize].is_none();
            let texture = canvas.textures[pixels.layer as usize].get_or_insert_with(|| Texture::new(ops, canvas_size, Usage::Canvas));
            let rect = Rect { x: 0, y: 0, w: pixels.w as i32, h: pixels.h as i32 };
            self.ops.push(Op::Update { slot: scratch.clone(), bytes: Arc::clone(&pixels.bytes) });
            self.ops.push(Op::Copy { src: scratch.clone(), dst: texture.slot.clone(), rect, to: [cell.x, cell.y] });
        }
        free_later(layers);
        s.sent[index] = Some(boxes);
        if created {
            self.mark_binding(set);
        }
    }

    /// Keeps the packed layout and frees the scratch (a `Free`, charged 0); queues no texture work.
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, _pages: Option<Vec<Vec<u8>>>) {
        let Some(s) = self.sets.get_mut(&set) else { return };
        s.pages = sheet.pages.iter().map(|_| None).collect();
        if let Some(slot) = s.canvas.as_mut().and_then(|c| c.scratch.take()) {
            self.ops.push(Op::Free { slot, drawable: None });
        }
        // Nothing drawn: no page will replace the canvas.
        if sheet.pages.is_empty()
            && let Some(canvas) = s.canvas.take()
        {
            canvas.textures.into_iter().flatten().for_each(|t| self.retired.retire(t));
        }
        s.sheet = Some(sheet);
    }

    /// The page texture, then a GPU copy of each of its cells' drawn boxes from the canvas.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return Ok(()) };
        let (Some(sheet), Some(canvas)) = (&s.sheet, &s.canvas) else { return Ok(()) };
        let page = sheet.pages[index];
        let Some(source) = &canvas.textures[page.layer as usize] else { return Ok(()) };
        let texture = Texture::new(&mut self.ops, page.size, Usage::Page);
        for (frame, c) in sheet.cells_on(index) {
            let rect = cropped(cell_rect(frame, canvas.grid.cols, s.size), c.rect);
            self.ops.push(Op::Copy { src: source.slot.clone(), dst: texture.slot.clone(), rect, to: [c.at[0] as i32, c.at[1] as i32] });
        }
        s.pages[index] = Some(texture);
        self.mark_binding(set);
        Ok(())
    }

    /// The sheet cell once its page is bound; before that the drawn box in the frame's canvas cell, once the frame was
    /// sent and the layer's canvas texture is bound. Empty for a layer the frame draws nothing on; nothing for a set
    /// with a refused texture.
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region> {
        let s = self.sets.get(&set).filter(|s| !s.refused)?;
        if let Some(sheet) = &s.sheet {
            let Some(c) = sheet.cell(index, layer) else { return (index < sheet.frames()).then_some(Region::EMPTY) };
            if let Some(page) = s.pages[c.page].as_ref().filter(|p| p.bound) {
                let rect = Rect { x: c.at[0] as i32, y: c.at[1] as i32, w: c.rect.w, h: c.rect.h };
                return Some(Region { texture: page.reference(), rect, at: [c.rect.x, c.rect.y] });
            }
        }
        let Some(b) = s.sent.get(index)?.as_ref()?[layer as usize] else { return Some(Region::EMPTY) };
        let canvas = s.canvas.as_ref()?;
        let texture = canvas.textures[layer as usize].as_ref().filter(|t| t.bound)?;
        Some(Region { texture: texture.reference(), rect: cropped(cell_rect(index, canvas.grid.cols, s.size), b), at: [b.x, b.y] })
    }

    fn free(&mut self, set: SetId) {
        self.binding.retain(|&s| s != set);
        self.failed.retain(|&(s, _)| s != set);
        if let Some(s) = self.sets.remove(&set) {
            self.release(s);
        }
    }

    /// Frees what free-after-rebind allows, sends the game frame's ops as one render-thread batch, then binds what the
    /// render thread created (in `safe`, this batch's textures already) and notes sets with a refused texture for
    /// `take_failed`. Reports the batches that finished since the last flush: their summed render-thread time and
    /// bytes (in `safe`, this flush's own batch).
    fn flush(&mut self) -> FlushReport {
        let ops = self.next_batch();
        if !ops.is_empty() {
            let bytes = ops.iter().map(Op::uploaded).sum();
            let batch = Batch { ops: Mutex::new(ops), bytes, timing: self.timing.clone() };
            RenderingServer::singleton().call_on_render_thread(&Callable::from_custom(batch));
        }
        self.bind_created();
        match self.timing.take() {
            Some((ms, bytes)) => FlushReport { batch_ms: Some(ms), bytes },
            None => FlushReport::default(),
        }
    }

    fn take_failed(&mut self) -> Vec<(SetId, UploadError)> {
        std::mem::take(&mut self.failed)
    }
}

impl RdUploader {
    /// Retires a removed set's drawable textures and frees its scratch.
    fn release(&mut self, s: Set) {
        if let Some(mut canvas) = s.canvas {
            if let Some(slot) = canvas.scratch.take() {
                self.ops.push(Op::Free { slot, drawable: None });
            }
            canvas.textures.into_iter().flatten().for_each(|t| self.retired.retire(t));
        }
        s.pages.into_iter().flatten().for_each(|t| self.retired.retire(t));
    }
}

impl Drop for RdUploader {
    /// Frees every texture at once: the owner drops the uploader only once nothing draws its textures any more.
    fn drop(&mut self) {
        for id in self.sets.keys().copied().collect::<Vec<_>>() {
            self.free(id);
        }
        let retired: Vec<Texture> = self.retired.drain().collect();
        for texture in retired {
            texture.free(&mut self.ops);
        }
        if !self.ops.is_empty() {
            let ops = std::mem::take(&mut self.ops);
            let batch = Batch { ops: Mutex::new(ops), bytes: 0, timing: self.timing.clone() };
            RenderingServer::singleton().call_on_render_thread(&Callable::from_custom(batch));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_updates_count_as_uploaded_bytes() {
        let slot = Slot::default;
        assert_eq!(Op::Update { slot: slot(), bytes: vec![0; 64].into() }.uploaded(), 64);
        assert_eq!(Op::Create { slot: slot(), drawable: None, w: 10, h: 20, usage: Usage::Canvas }.uploaded(), 0);
        let rect = Rect { x: 5, y: 5, w: 3, h: 2 };
        assert_eq!(Op::Copy { src: slot(), dst: slot(), rect, to: [0, 0] }.uploaded(), 0);
    }

    #[test]
    fn batch_timing_is_taken_once() {
        let timing = BatchTiming::default();
        assert_eq!(timing.take(), None);
        timing.add(1.5, 4096);
        assert_eq!(timing.take(), Some((1.5, 4096)));
        assert_eq!(timing.take(), None);
    }

    #[test]
    fn batches_finished_between_flushes_add_up() {
        let timing = BatchTiming::default();
        timing.clone().add(0.5, 1000);
        timing.add(0.25, 24);
        assert_eq!(timing.take(), Some((0.75, 1024)));
    }

    #[test]
    fn batch_bytes_saturate() {
        let timing = BatchTiming::default();
        timing.add(1.0, usize::MAX);
        assert_eq!(timing.take(), Some((1.0, u32::MAX as usize)));
    }

    // --- the uploader against a stand-in for the render thread, without Godot ---

    /// What a batch did on the device, in order.
    #[derive(Debug, PartialEq)]
    enum Ev {
        Create(Usage, [u32; 2]),
        Update(usize),
        Copy { from: Usage, to: Usage, rect: Rect, at: [i32; 2] },
        Free(Usage),
    }

    /// Stands in for the render thread: runs a batch in queue order, gives every texture a RID and its drawable
    /// texture another, and refuses canvas textures when told to. An op on a texture that does not exist (a copy
    /// before its creation, a double free) panics.
    #[derive(Default)]
    struct Device {
        next: u64,
        made: HashMap<u64, Usage>,
        /// Every texture made, in order, with the reference `region` returns for it.
        refs: Vec<(Usage, TextureRef)>,
        log: Vec<Ev>,
        refuse_canvas: bool,
    }

    impl Device {
        fn usage(&self, slot: &Slot) -> Usage {
            *self.made.get(&slot.load(Ordering::Acquire)).expect("a texture that exists")
        }

        fn run(&mut self, ops: Vec<Op>) {
            for op in ops {
                match op {
                    Op::Create { slot, drawable, w, h, usage } => {
                        self.log.push(Ev::Create(usage, [w, h]));
                        if usage == Usage::Canvas && self.refuse_canvas {
                            slot.store(REFUSED, Ordering::Release);
                            drawable.iter().for_each(|d| d.store(REFUSED, Ordering::Release));
                            continue;
                        }
                        self.next += 1;
                        self.made.insert(self.next, usage);
                        slot.store(self.next, Ordering::Release);
                        let shown = self.next + 1000;
                        drawable.iter().for_each(|d| d.store(shown, Ordering::Release));
                        self.refs.push((usage, TextureRef(shown)));
                    }
                    // The real device skips ops on a texture it refused.
                    Op::Update { slot, .. } | Op::Copy { dst: slot, .. } if slot.load(Ordering::Acquire) == REFUSED => {}
                    Op::Update { slot, bytes } => {
                        self.usage(&slot);
                        self.log.push(Ev::Update(bytes.len()));
                    }
                    Op::Copy { src, dst, rect, to } => {
                        let (from, to_usage) = (self.usage(&src), self.usage(&dst));
                        self.log.push(Ev::Copy { from, to: to_usage, rect, at: to });
                    }
                    Op::Free { slot, .. } => {
                        let usage = self.made.remove(&slot.load(Ordering::Acquire)).expect("a texture freed once");
                        self.log.push(Ev::Free(usage));
                    }
                }
            }
        }

        fn texture(&self, n: usize) -> TextureRef {
            self.refs[n].1
        }
    }

    /// An uploader and its device. Never dropped (`ManuallyDrop`): dropping an `RdUploader` with textures calls Godot.
    struct Rig {
        u: std::mem::ManuallyDrop<RdUploader>,
        dev: Device,
    }

    impl Rig {
        fn new() -> Rig {
            let u = RdUploader {
                max_texture_size: 4096,
                sets: HashMap::new(),
                ops: Vec::new(),
                binding: Vec::new(),
                retired: Retired::default(),
                timing: BatchTiming::default(),
                failed: Vec::new(),
            };
            Rig { u: std::mem::ManuallyDrop::new(u), dev: Device::default() }
        }

        /// One game frame with the render thread running the batch inside `flush` (`--render-thread safe`): what the
        /// batch made is bound by the same flush. Returns what the batch did.
        fn flush_safe(&mut self) -> Vec<Ev> {
            let ops = self.u.next_batch();
            self.dev.run(ops);
            self.u.bind_created();
            std::mem::take(&mut self.dev.log)
        }

        /// One game frame with the batch running after `flush` returned (`--render-thread separate`): the flush binds
        /// what earlier batches made, so this batch's textures are bound by the next flush.
        fn flush_separate(&mut self) -> Vec<Ev> {
            let ops = self.u.next_batch();
            self.u.bind_created();
            self.dev.run(ops);
            std::mem::take(&mut self.dev.log)
        }
    }

    const SET: SetId = SetId(1);
    const BOX: Rect = Rect { x: 1, y: 1, w: 2, h: 2 };
    const WIDE: Rect = Rect { x: 0, y: 0, w: 3, h: 1 };
    const CELL: Rect = Rect { x: 0, y: 0, w: 8, h: 8 };

    /// Four 8×8 frames: the canvas is one row of four cells, 32×8.
    fn plan() -> Plan {
        Plan { size: [8, 8], origin: [4, 4], frames: 4, fps: 30.0, looping: false }
    }

    fn on(layer: Layer, drawn: Option<Rect>) -> LayerPixels {
        LayerPixels { layer, bytes: vec![255; 8 * 8 * 4].into(), w: 8, h: 8, drawn }
    }

    fn into_scratch(at: [i32; 2]) -> Ev {
        Ev::Copy { from: Usage::Scratch, to: Usage::Canvas, rect: CELL, at }
    }

    #[test]
    fn create_charges_the_scratch_only() {
        let r = Rig::new();
        assert_eq!(r.u.create_bytes(&plan()), 8 * 8 * 4, "the canvas textures come later, with the frames");
        assert_eq!(r.u.create_bytes(&Plan { frames: 0, ..plan() }), 0, "nothing to hold");
        assert_eq!(r.u.create_bytes(&Plan { size: [5000, 8], ..plan() }), 0, "too large to create at all");
    }

    #[test]
    fn a_layers_canvas_is_made_by_the_first_frame_drawing_on_it_before_its_first_copy() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        assert_eq!(r.flush_safe(), [Ev::Create(Usage::Scratch, [8, 8])], "create makes only the scratch");

        // A layer entry without pixels draws nothing and makes no canvas.
        r.u.frame(SET, 0, vec![on(Layer::Back, None), on(Layer::Base, Some(BOX))]);
        assert_eq!(r.flush_safe(), [Ev::Create(Usage::Canvas, [32, 8]), Ev::Update(256), into_scratch([0, 0])]);

        r.u.frame(SET, 1, vec![on(Layer::Base, Some(BOX)), on(Layer::Front, Some(BOX))]);
        let log = r.flush_safe();
        assert_eq!(
            log,
            [Ev::Update(256), into_scratch([8, 0]), Ev::Create(Usage::Canvas, [32, 8]), Ev::Update(256), into_scratch([8, 0])],
            "Front gets its canvas when frame 1 first draws on it, Base keeps its own"
        );

        r.u.frame(SET, 2, vec![on(Layer::Base, Some(BOX)), on(Layer::Front, Some(BOX))]);
        assert_eq!(r.flush_safe(), [Ev::Update(256), into_scratch([16, 0]), Ev::Update(256), into_scratch([16, 0])]);
        let canvases = r.dev.refs.iter().filter(|(u, _)| *u == Usage::Canvas).count();
        assert_eq!(canvases, 2, "never one for Back or Light");
    }

    #[test]
    fn a_frame_is_served_from_the_canvas_only_once_its_layers_texture_is_bound() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.flush_separate();
        r.u.frame(SET, 0, vec![on(Layer::Base, Some(BOX))]);
        r.flush_separate();
        assert_eq!(r.u.region(SET, 0, Layer::Base), None, "its batch ran after the flush that would bind the texture");
        for layer in [Layer::Back, Layer::Front, Layer::Light] {
            assert_eq!(r.u.region(SET, 0, layer), Some(Region::EMPTY), "nothing drawn there, so nothing to wait for");
        }
        assert_eq!(r.u.region(SET, 1, Layer::Back), None, "frame 1 was not sent");
        r.flush_separate();
        let base = Region { texture: r.dev.texture(1), rect: BOX, at: [1, 1] };
        assert_eq!(r.u.region(SET, 0, Layer::Base), Some(base));

        // The first frame on a layer waits one more game frame for that layer's texture; the layers already bound do not.
        r.u.frame(SET, 1, vec![on(Layer::Base, Some(BOX)), on(Layer::Front, Some(BOX))]);
        r.flush_separate();
        let cell = Rect { x: 9, y: 1, w: 2, h: 2 };
        assert_eq!(r.u.region(SET, 1, Layer::Base), Some(Region { texture: r.dev.texture(1), rect: cell, at: [1, 1] }));
        assert_eq!(r.u.region(SET, 1, Layer::Front), None);
        assert_eq!(r.u.region(SET, 1, Layer::Light), Some(Region::EMPTY));
        r.flush_separate();
        assert_eq!(r.u.region(SET, 1, Layer::Front), Some(Region { texture: r.dev.texture(2), rect: cell, at: [1, 1] }));
    }

    #[test]
    fn a_safe_render_thread_binds_a_new_layers_texture_in_the_flush_that_sent_the_frame() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Front, Some(BOX))]);
        assert_eq!(r.u.region(SET, 0, Layer::Front), None, "queued, not run");
        r.flush_safe();
        assert_eq!(r.u.region(SET, 0, Layer::Front).map(|g| g.texture), Some(r.dev.texture(1)));
    }

    #[test]
    fn a_finished_set_moves_to_pages_and_frees_its_scratch_and_only_the_canvases_it_made() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            let mut layers = vec![on(Layer::Base, Some(BOX))];
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            if i >= 2 {
                layers.push(on(Layer::Front, Some(WIDE)));
                b[Layer::Front as usize] = Some(WIDE);
            }
            boxes.push(b);
            r.u.frame(SET, i, layers);
        }
        r.flush_safe();
        let sheet = Arc::new(SheetLayout::pack(&boxes, 4096, MAX_PAGE_BYTES).unwrap());
        assert_eq!(sheet.pages.len(), 2, "Base and Front");
        r.u.complete(SET, sheet, None);
        assert_eq!(r.flush_separate(), [Ev::Free(Usage::Scratch)]);
        let canvas = |frame, layer| r.u.region(SET, frame, layer).map(|g| g.texture);
        assert_eq!(canvas(2, Layer::Base), Some(r.dev.texture(1)));

        r.u.page(SET, 0).unwrap();
        r.u.page(SET, 1).unwrap();
        let from_canvas = |frame: i32, rect: Rect, at: [i32; 2]| Ev::Copy {
            from: Usage::Canvas,
            to: Usage::Page,
            rect: Rect { x: frame * 8 + rect.x, y: rect.y, w: rect.w, h: rect.h },
            at,
        };
        assert_eq!(
            r.flush_separate(),
            [
                Ev::Create(Usage::Page, [8, 2]),
                from_canvas(0, BOX, [0, 0]),
                from_canvas(1, BOX, [2, 0]),
                from_canvas(2, BOX, [4, 0]),
                from_canvas(3, BOX, [6, 0]),
                Ev::Create(Usage::Page, [6, 1]),
                from_canvas(2, WIDE, [0, 0]),
                from_canvas(3, WIDE, [3, 0]),
            ]
        );
        assert_eq!(r.u.region(SET, 2, Layer::Base).map(|g| g.texture), Some(r.dev.texture(1)), "pages not bound yet");
        r.flush_separate();
        let on_page = Region { texture: r.dev.texture(3), rect: Rect { x: 4, y: 0, w: 2, h: 2 }, at: [1, 1] };
        assert_eq!(r.u.region(SET, 2, Layer::Base), Some(on_page));
        let front = Region { texture: r.dev.texture(4), rect: Rect { x: 0, y: 0, w: 3, h: 1 }, at: [0, 0] };
        assert_eq!(r.u.region(SET, 2, Layer::Front), Some(front));
        assert_eq!(r.u.region(SET, 0, Layer::Front), Some(Region::EMPTY));

        assert_eq!(r.flush_separate(), [Ev::Free(Usage::Canvas), Ev::Free(Usage::Canvas)], "the canvases, once no item points at them");
        assert_eq!(r.dev.made.len(), 2, "only the pages are left");
    }

    #[test]
    fn a_look_that_draws_nothing_is_ready_once_sent_and_makes_no_texture_or_page() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        for frame in 0..2 {
            r.u.frame(SET, frame, vec![]);
        }
        for layer in Layer::ALL {
            assert_eq!(r.u.region(SET, 0, layer), Some(Region::EMPTY), "ready before anything was even flushed");
            assert_eq!(r.u.region(SET, 2, layer), None, "frame 2 was not sent");
        }
        for frame in 2..4 {
            r.u.frame(SET, frame, vec![]);
        }
        let sheet = SheetLayout::pack(&[[None; 4]; 4], 4096, MAX_PAGE_BYTES).unwrap();
        assert!(sheet.pages.is_empty());
        r.u.complete(SET, Arc::new(sheet), None);
        let mut log = r.flush_safe();
        for _ in 0..3 {
            log.extend(r.flush_safe());
        }
        assert_eq!(log, [Ev::Create(Usage::Scratch, [8, 8]), Ev::Free(Usage::Scratch)], "no canvas, no page");
        for layer in Layer::ALL {
            assert_eq!(r.u.region(SET, 3, layer), Some(Region::EMPTY));
            assert_eq!(r.u.region(SET, 4, layer), None, "past the last frame");
        }
        assert!(r.dev.made.is_empty());
    }

    #[test]
    fn freeing_a_half_made_set_frees_its_scratch_and_every_canvas_texture_once() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, Some(BOX))]);
        r.u.frame(SET, 1, vec![on(Layer::Front, Some(BOX))]);
        r.u.free(SET);
        assert_eq!(r.u.region(SET, 0, Layer::Base), None);
        let mut log = Vec::new();
        for _ in 0..4 {
            log.extend(r.flush_safe());
        }
        assert_eq!(log.iter().filter(|e| **e == Ev::Free(Usage::Canvas)).count(), 2);
        assert_eq!(log.iter().filter(|e| **e == Ev::Free(Usage::Scratch)).count(), 1);
        assert!(r.dev.made.is_empty(), "nothing leaks, nothing is freed twice");
    }

    #[test]
    fn a_refused_late_layer_fails_the_set_and_queues_no_more_work() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, Some(BOX))]);
        r.flush_safe();
        assert!(r.u.take_failed().is_empty());
        assert!(r.u.region(SET, 0, Layer::Base).is_some());

        r.dev.refuse_canvas = true;
        r.u.frame(SET, 1, vec![on(Layer::Base, Some(BOX)), on(Layer::Front, Some(BOX))]);
        r.flush_safe();
        let failed = r.u.take_failed();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].0, SET);
        assert!(matches!(failed[0].1, UploadError::Device(_)));
        assert_eq!(r.u.region(SET, 0, Layer::Base), None, "a refused set draws nothing, even what it drew before");
        r.u.frame(SET, 2, vec![on(Layer::Base, Some(BOX))]);
        assert!(r.u.ops.is_empty());
    }
}
