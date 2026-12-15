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
//! A set streams into a canvas: one texture per layer holding every frame in cells of the canvas's size, made when the
//! first frame draws on that layer. A frame's layer reaches its cell as only its drawn rect: a texture of the rect's
//! size is made with its pixels (`texture_create` with data; `texture_update` takes whole textures only), copied to the
//! rect's place in the cell and freed, so no upload is larger than the rect; a layer a frame draws nothing on is not
//! uploaded. Once complete, each page of the packed sheet is a new texture filled by GPU copies of the frames' drawn
//! rects from the canvas; when every page is bound the canvas is freed.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use godot::builtin::{Array, Callable, PackedByteArray, Rid, RustCallable, Variant, Vector3};
use godot::classes::rendering_device::{DataFormat, Limit, TextureType, TextureUsageBits};
use godot::classes::{RdTextureFormat, RdTextureView, RenderingDevice, RenderingServer};
use godot::global::Error;
use godot::obj::{Gd, NewGd, Singleton};
use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{
    FlushReport, LayerPixels, PageFormat, PageLayout, Plan, Region, SetId, SheetLayout, TextureRef, UploadError, Uploader, free_later,
};

use crate::sheet::{Retired, canvas_grid, cell_rect, cropped};

/// A texture RID made by an op that runs later on the render thread; 0 until then, [`REFUSED`] if the device refused
/// to make it.
pub type Slot = Arc<AtomicU64>;

/// What a [`Slot`] holds when the render thread could not make its texture. No RID has this value.
pub const REFUSED: u64 = u64::MAX;

/// What a [`Slot`] holds until the render thread ran its op.
const PENDING: u64 = 0;

/// What the `done` slot of a [`Op::Copy`] holds once the copy was made.
const COPIED: u64 = 1;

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
    /// One drawn rect on its way into the canvas: made with its pixels, copied from, freed.
    Stage,
    /// A finished-sheet page: copied into, sampled.
    Page,
}

impl Usage {
    fn bits(self) -> TextureUsageBits {
        match self {
            Usage::Canvas => {
                TextureUsageBits::SAMPLING_BIT | TextureUsageBits::CAN_COPY_TO_BIT | TextureUsageBits::CAN_COPY_FROM_BIT
            }
            Usage::Stage => TextureUsageBits::CAN_UPDATE_BIT | TextureUsageBits::CAN_COPY_FROM_BIT,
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
    /// A [`Usage::Stage`] texture of `w`×`h` made with `bytes` as its pixels (RGBA8, `w * h * 4` bytes); its RID goes
    /// into `slot`.
    Stage { slot: Slot, w: u32, h: u32, bytes: Arc<[u8]> },
    /// `rect` of `src` to `to` (top-left) in `dst`; `done` gets [`COPIED`], or [`REFUSED`] if either texture was
    /// refused or the device failed the copy.
    Copy { src: Slot, dst: Slot, rect: Rect, to: [i32; 2], done: Slot },
    /// The RenderingServer texture in `drawable` (if any), then the device texture in `slot`.
    Free { slot: Slot, drawable: Option<Slot> },
}

impl Op {
    /// The bytes it copies from CPU memory, the only work the batch timer sees grow with size: a `Stage`'s pixel bytes;
    /// 0 for the rest (texture creation without data and GPU copies cost the render thread next to nothing).
    pub fn uploaded(&self) -> usize {
        match self {
            Op::Stage { bytes, .. } => bytes.len(),
            Op::Create { .. } | Op::Copy { .. } | Op::Free { .. } => 0,
        }
    }

    /// Runs the call; a `Stage` copies its pixels through `upload`, one buffer the whole batch reuses, and hands
    /// them back for the caller to free off this thread. A texture the device refused stores [`REFUSED`] in its slots
    /// (the main thread reports its set failed), and ops on it are skipped; a copy stores [`COPIED`] or, when a texture
    /// is refused or the device fails it, [`REFUSED`] in its `done`.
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
            Op::Stage { slot, w, h, bytes } => {
                let mut format = RdTextureFormat::new_gd();
                format.set_format(DataFormat::R8G8B8A8_UNORM);
                format.set_texture_type(TextureType::TYPE_2D);
                format.set_width(w);
                format.set_height(h);
                format.set_usage_bits(Usage::Stage.bits());
                upload.resize(bytes.len());
                upload.as_mut_slice().copy_from_slice(&bytes);
                let data = Array::from(std::slice::from_ref(&*upload));
                let created = device.texture_create_ex(&format, view).data(&data).done();
                slot.store(if created.is_valid() { created.to_u64() } else { REFUSED }, Ordering::Release);
                return Some(bytes);
            }
            Op::Copy { src, dst, rect, to, done } => {
                let (src, dst) = (rid(&src), rid(&dst));
                let copied = src.is_valid()
                    && dst.is_valid()
                    && device
                        .texture_copy(
                            src,
                            dst,
                            Vector3::new(rect.x as f32, rect.y as f32, 0.0),
                            Vector3::new(to[0] as f32, to[1] as f32, 0.0),
                            Vector3::new(rect.w as f32, rect.h as f32, 1.0),
                            0,
                            0,
                            0,
                            0,
                        )
                        == Error::OK;
                done.store(if copied { COPIED } else { REFUSED }, Ordering::Release);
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

/// The uncropped streaming textures of a set, one per layer a frame has drawn on so far. A frame is written into a
/// cell of `grid` through a stage texture of its drawn rect.
struct Canvas {
    grid: PageLayout,
    textures: Layers,
}

struct Set {
    size: [u32; 2],
    canvas: Option<Canvas>,
    /// The outcome of each copy queued and not yet seen to have run: [`PENDING`] until the render thread ran it, then
    /// [`COPIED`] or [`REFUSED`] (dropped by `bind` once it has run).
    copies: Vec<Slot>,
    /// Per frame that reached the canvas: its drawn rect per layer (indexed by `Layer as usize`).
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
    /// a texture of it (a canvas, a stage or a page) or failed a copy.
    fn bind(set: &mut Set, retired: &mut Retired<Texture>) -> Option<bool> {
        let mut waiting = false;
        if let Some(canvas) = &mut set.canvas {
            for texture in canvas.textures.iter_mut().flatten() {
                waiting |= !texture.bind()?;
            }
        }
        // A copy that did not happen left a hole in a cell or a page; one not run yet keeps the set waiting. A copy
        // that ran is forgotten, so a set holds only the copies of batches not yet seen.
        let mut failed = false;
        set.copies.retain(|copy| match copy.load(Ordering::Acquire) {
            REFUSED => {
                failed = true;
                false
            }
            PENDING => true,
            _ => false,
        });
        if failed {
            return None;
        }
        waiting |= !set.copies.is_empty();
        for page in set.pages.iter_mut().flatten() {
            // Binds every texture that is ready, not just up to the first that is not.
            waiting |= !page.bind()?;
        }
        // emission pages are not made yet: only the colour pages gate the canvas
        let bound = |sheet: &Arc<SheetLayout>| {
            sheet.pages.iter().zip(&set.pages).all(|(sp, p)| sp.format != PageFormat::Rgba8 || p.as_ref().is_some_and(|p| p.bound))
        };
        if set.sheet.as_ref().is_some_and(bound) {
            if let Some(canvas) = set.canvas.take() {
                canvas.textures.into_iter().flatten().for_each(|t| retired.rebound(t));
            }
            waiting = !set.copies.is_empty();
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

    /// Makes nothing: a layer's canvas texture comes with the first frame that draws on it (`frame`). The canvas is
    /// not cleared: `frame` writes a rect of a cell before `region` returns it or `page` copies from it, and nothing
    /// else of a cell is ever read.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        let canvas = canvas_grid(plan.frames, plan.size, self.max_texture_size)?.map(|grid| Canvas { grid, textures: Default::default() });
        let s = Set { size: plan.size, canvas, copies: Vec::new(), sent: vec![None; plan.frames], sheet: None, pages: Vec::new(), refused: false };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        self.mark_binding(set);
        Ok(())
    }

    /// Per layer the frame draws on: a stage texture of the layer's drawn rect size made with its pixels, a copy of it
    /// to the rect's place in the frame's canvas cell, and its free; the first frame to draw on a layer queues that
    /// layer's canvas texture before its copy. So no upload is larger than its rect. The set is bound again whenever
    /// the frame queued a copy: a stage the device refuses, or a copy it fails, leaves a hole in the cell that `bind`
    /// must see before `region` serves it. `layers` goes to `free_later` whole, the `Vec` too: a worker allocated it,
    /// and a chunk of a worker's malloc arena freed here would come back from this thread's cache for its own small
    /// allocations, which then wait on that arena's lock while the worker trims the arena.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return free_later(layers) };
        let Some(canvas) = s.canvas.as_mut() else { return free_later(layers) };
        let cell = cell_rect(index, canvas.grid.cols, s.size);
        let canvas_size = canvas.grid.size(s.size);
        let mut boxes = [None; 4];
        for pixels in &layers {
            let r = pixels.rect;
            boxes[pixels.layer as usize] = Some(r);
            let ops = &mut self.ops;
            let texture = canvas.textures[pixels.layer as usize].get_or_insert_with(|| Texture::new(ops, canvas_size, Usage::Canvas));
            let (stage, done) = (Slot::default(), Slot::default());
            self.ops.push(Op::Stage { slot: stage.clone(), w: r.w as u32, h: r.h as u32, bytes: Arc::clone(&pixels.bytes) });
            self.ops.push(Op::Copy {
                src: stage.clone(),
                dst: texture.slot.clone(),
                rect: Rect { x: 0, y: 0, ..r },
                to: [cell.x + r.x, cell.y + r.y],
                done: done.clone(),
            });
            self.ops.push(Op::Free { slot: stage, drawable: None });
            s.copies.push(done);
        }
        let copied = !layers.is_empty();
        free_later(layers);
        s.sent[index] = Some(boxes);
        if copied {
            self.mark_binding(set);
        }
    }

    /// Keeps the packed layout; queues no texture work.
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, _pages: Option<Vec<Vec<u8>>>) {
        let Some(s) = self.sets.get_mut(&set) else { return };
        s.pages = sheet.pages.iter().map(|_| None).collect();
        // Nothing drawn: no page will replace the canvas.
        if sheet.pages.is_empty()
            && let Some(canvas) = s.canvas.take()
        {
            canvas.textures.into_iter().flatten().for_each(|t| self.retired.retire(t));
        }
        s.sheet = Some(sheet);
    }

    /// The page texture, then a GPU copy of each of its cells' drawn boxes from the canvas; a copy that fails fails
    /// the set (`bind`).
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return Ok(()) };
        let (Some(sheet), Some(canvas)) = (&s.sheet, &s.canvas) else { return Ok(()) };
        let page = sheet.pages[index];
        if page.format != PageFormat::Rgba8 {
            return Ok(());
        }
        let Some(source) = &canvas.textures[page.layer as usize] else { return Ok(()) };
        let texture = Texture::new(&mut self.ops, page.size, Usage::Page);
        for (frame, c) in sheet.cells_on(index) {
            let rect = cropped(cell_rect(frame, canvas.grid.cols, s.size), c.rect);
            let done = Slot::default();
            self.ops.push(Op::Copy { src: source.slot.clone(), dst: texture.slot.clone(), rect, to: [c.at[0] as i32, c.at[1] as i32], done: done.clone() });
            s.copies.push(done);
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
    /// Retires a removed set's drawable textures; the stage textures it still holds were queued for freeing with the
    /// frames that made them.
    fn release(&mut self, s: Set) {
        if let Some(canvas) = s.canvas {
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
    fn only_a_stage_counts_as_uploaded_bytes() {
        let slot = Slot::default;
        assert_eq!(Op::Stage { slot: slot(), w: 4, h: 4, bytes: vec![0; 64].into() }.uploaded(), 64);
        assert_eq!(Op::Create { slot: slot(), drawable: None, w: 10, h: 20, usage: Usage::Canvas }.uploaded(), 0);
        let rect = Rect { x: 5, y: 5, w: 3, h: 2 };
        assert_eq!(Op::Copy { src: slot(), dst: slot(), rect, to: [0, 0], done: slot() }.uploaded(), 0);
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
        Stage { size: [u32; 2], bytes: usize },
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
        refuse_stage: bool,
        /// The device takes the copies and fails them.
        fail_copy: bool,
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
                    Op::Stage { slot, w, h, bytes } => {
                        assert_eq!(bytes.len(), w as usize * h as usize * 4, "a stage holds exactly its rect");
                        self.log.push(Ev::Stage { size: [w, h], bytes: bytes.len() });
                        if self.refuse_stage {
                            slot.store(REFUSED, Ordering::Release);
                            continue;
                        }
                        self.next += 1;
                        self.made.insert(self.next, Usage::Stage);
                        slot.store(self.next, Ordering::Release);
                    }
                    // The real device skips ops on a texture it refused.
                    Op::Free { slot, .. } if slot.load(Ordering::Acquire) == REFUSED => {}
                    Op::Copy { src, dst, done, .. } if [&src, &dst].iter().any(|s| s.load(Ordering::Acquire) == REFUSED) => {
                        done.store(REFUSED, Ordering::Release);
                    }
                    Op::Copy { src, dst, rect, to, done } => {
                        let (from, to_usage) = (self.usage(&src), self.usage(&dst));
                        self.log.push(Ev::Copy { from, to: to_usage, rect, at: to });
                        done.store(if self.fail_copy { REFUSED } else { COPIED }, Ordering::Release);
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

    /// Four 8×8 frames: the canvas is one row of four cells, 32×8.
    fn plan() -> Plan {
        Plan { size: [8, 8], origin: [4, 4], frames: 4, fps: 30.0, looping: false }
    }

    /// A layer drawn in `rect`: the rect's own bytes, as the baker hands them.
    fn on(layer: Layer, rect: Rect) -> LayerPixels {
        LayerPixels { layer, rect, bytes: vec![255; rect.w as usize * rect.h as usize * 4].into(), emit: None }
    }

    /// What one layer's `rect` of a frame whose canvas cell starts at `cell` does on the device: a stage of the rect's
    /// size and bytes, its copy to the rect's place in the cell, its free.
    fn staged(rect: Rect, cell: [i32; 2]) -> Vec<Ev> {
        vec![
            Ev::Stage { size: [rect.w as u32, rect.h as u32], bytes: rect.w as usize * rect.h as usize * 4 },
            Ev::Copy { from: Usage::Stage, to: Usage::Canvas, rect: Rect { x: 0, y: 0, ..rect }, at: [cell[0] + rect.x, cell[1] + rect.y] },
            Ev::Free(Usage::Stage),
        ]
    }

    fn seq(parts: Vec<Vec<Ev>>) -> Vec<Ev> {
        parts.into_iter().flatten().collect()
    }

    #[test]
    fn a_frame_uploads_its_rects_bytes_and_not_its_canvas_cell() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        assert!(r.u.ops.is_empty(), "create makes nothing");
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX), on(Layer::Front, WIDE)]);
        let uploaded: usize = r.u.ops.iter().map(Op::uploaded).sum();
        assert_eq!(uploaded, 2 * 2 * 4 + 3 * 4, "a 2 x 2 and a 3 x 1 rect, not two 8 x 8 cells of 256 bytes");
    }

    #[test]
    fn a_layers_canvas_is_made_by_the_first_frame_drawing_on_it_before_its_first_copy() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        assert_eq!(r.flush_safe(), [], "create makes nothing");

        // Only Base is drawn on: only Base gets a canvas.
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        assert_eq!(r.flush_safe(), seq(vec![vec![Ev::Create(Usage::Canvas, [32, 8])], staged(BOX, [0, 0])]));

        r.u.frame(SET, 1, vec![on(Layer::Base, BOX), on(Layer::Front, BOX)]);
        assert_eq!(
            r.flush_safe(),
            seq(vec![staged(BOX, [8, 0]), vec![Ev::Create(Usage::Canvas, [32, 8])], staged(BOX, [8, 0])]),
            "Front gets its canvas when frame 1 first draws on it, Base keeps its own"
        );

        r.u.frame(SET, 2, vec![on(Layer::Base, BOX), on(Layer::Front, BOX)]);
        assert_eq!(r.flush_safe(), seq(vec![staged(BOX, [16, 0]), staged(BOX, [16, 0])]));
        let canvases = r.dev.refs.iter().filter(|(u, _)| *u == Usage::Canvas).count();
        assert_eq!(canvases, 2, "never one for Back or Light");
    }

    #[test]
    fn a_frame_is_served_from_the_canvas_only_once_its_layers_texture_is_bound() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.flush_separate();
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        r.flush_separate();
        assert_eq!(r.u.region(SET, 0, Layer::Base), None, "its batch ran after the flush that would bind the texture");
        for layer in [Layer::Back, Layer::Front, Layer::Light] {
            assert_eq!(r.u.region(SET, 0, layer), Some(Region::EMPTY), "nothing drawn there, so nothing to wait for");
        }
        assert_eq!(r.u.region(SET, 1, Layer::Back), None, "frame 1 was not sent");
        r.flush_separate();
        let base = Region { texture: r.dev.texture(0), rect: BOX, at: [1, 1] };
        assert_eq!(r.u.region(SET, 0, Layer::Base), Some(base));

        // The first frame on a layer waits one more game frame for that layer's texture; the layers already bound do not.
        r.u.frame(SET, 1, vec![on(Layer::Base, BOX), on(Layer::Front, BOX)]);
        r.flush_separate();
        let cell = Rect { x: 9, y: 1, w: 2, h: 2 };
        assert_eq!(r.u.region(SET, 1, Layer::Base), Some(Region { texture: r.dev.texture(0), rect: cell, at: [1, 1] }));
        assert_eq!(r.u.region(SET, 1, Layer::Front), None);
        assert_eq!(r.u.region(SET, 1, Layer::Light), Some(Region::EMPTY));
        r.flush_separate();
        assert_eq!(r.u.region(SET, 1, Layer::Front), Some(Region { texture: r.dev.texture(1), rect: cell, at: [1, 1] }));
    }

    #[test]
    fn a_safe_render_thread_binds_a_new_layers_texture_in_the_flush_that_sent_the_frame() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Front, BOX)]);
        assert_eq!(r.u.region(SET, 0, Layer::Front), None, "queued, not run");
        r.flush_safe();
        assert_eq!(r.u.region(SET, 0, Layer::Front).map(|g| g.texture), Some(r.dev.texture(0)));
    }

    #[test]
    fn a_finished_set_moves_to_pages_and_frees_only_the_canvases_it_made() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            let mut layers = vec![on(Layer::Base, BOX)];
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            if i >= 2 {
                layers.push(on(Layer::Front, WIDE));
                b[Layer::Front as usize] = Some(WIDE);
            }
            boxes.push(b);
            r.u.frame(SET, i, layers);
        }
        r.flush_safe();
        let sheet = Arc::new(SheetLayout::pack(&boxes, 4096, MAX_PAGE_BYTES).unwrap());
        assert_eq!(sheet.pages.len(), 2, "Base and Front");
        r.u.complete(SET, sheet, None);
        assert_eq!(r.flush_separate(), [], "complete queues no texture work");
        let canvas = |frame, layer| r.u.region(SET, frame, layer).map(|g| g.texture);
        assert_eq!(canvas(2, Layer::Base), Some(r.dev.texture(0)));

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
        assert_eq!(r.u.region(SET, 2, Layer::Base).map(|g| g.texture), Some(r.dev.texture(0)), "pages not bound yet");
        r.flush_separate();
        let on_page = Region { texture: r.dev.texture(2), rect: Rect { x: 4, y: 0, w: 2, h: 2 }, at: [1, 1] };
        assert_eq!(r.u.region(SET, 2, Layer::Base), Some(on_page));
        let front = Region { texture: r.dev.texture(3), rect: Rect { x: 0, y: 0, w: 3, h: 1 }, at: [0, 0] };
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
        assert_eq!(log, [], "no canvas, no stage, no page");
        for layer in Layer::ALL {
            assert_eq!(r.u.region(SET, 3, layer), Some(Region::EMPTY));
            assert_eq!(r.u.region(SET, 4, layer), None, "past the last frame");
        }
        assert!(r.dev.made.is_empty());
    }

    #[test]
    fn freeing_a_half_made_set_frees_every_canvas_texture_and_stage_once() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        r.u.frame(SET, 1, vec![on(Layer::Front, BOX)]);
        r.u.free(SET);
        assert_eq!(r.u.region(SET, 0, Layer::Base), None);
        let mut log = Vec::new();
        for _ in 0..4 {
            log.extend(r.flush_safe());
        }
        assert_eq!(log.iter().filter(|e| **e == Ev::Free(Usage::Canvas)).count(), 2);
        assert_eq!(log.iter().filter(|e| **e == Ev::Free(Usage::Stage)).count(), 2);
        assert!(r.dev.made.is_empty(), "nothing leaks, nothing is freed twice");
    }

    #[test]
    fn a_refused_late_layer_fails_the_set_and_queues_no_more_work() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        r.flush_safe();
        assert!(r.u.take_failed().is_empty());
        assert!(r.u.region(SET, 0, Layer::Base).is_some());

        r.dev.refuse_canvas = true;
        r.u.frame(SET, 1, vec![on(Layer::Base, BOX), on(Layer::Front, BOX)]);
        r.flush_safe();
        let failed = r.u.take_failed();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].0, SET);
        assert!(matches!(failed[0].1, UploadError::Device(_)));
        assert_eq!(r.u.region(SET, 0, Layer::Base), None, "a refused set draws nothing, even what it drew before");
        r.u.frame(SET, 2, vec![on(Layer::Base, BOX)]);
        assert!(r.u.ops.is_empty());
    }

    #[test]
    fn a_refused_stage_fails_the_set_it_would_have_left_a_hole_in() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.dev.refuse_stage = true;
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        r.flush_safe();
        assert_eq!(r.u.take_failed().len(), 1);
        assert_eq!(r.u.region(SET, 0, Layer::Base), None);
    }

    /// A stage the device refuses after its layer's canvas exists leaves a hole in a cell `region` would return.
    #[test]
    fn a_stage_refused_after_its_layers_first_frame_fails_the_set_in_the_same_flush_safe() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        r.flush_safe();
        assert!(r.u.take_failed().is_empty());
        assert!(r.u.region(SET, 0, Layer::Base).is_some());

        r.dev.refuse_stage = true;
        r.u.frame(SET, 1, vec![on(Layer::Base, BOX)]);
        r.flush_safe();
        r.dev.refuse_stage = false;
        let failed = r.u.take_failed();
        assert_eq!(failed.len(), 1, "reported before any page: region(1) = {:?}", r.u.region(SET, 1, Layer::Base));
        assert_eq!(r.u.region(SET, 1, Layer::Base), None, "the hole is not drawn");
    }

    #[test]
    fn a_stage_refused_after_its_layers_first_frame_fails_the_set_by_the_next_flush_separate() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        for _ in 0..3 {
            r.flush_separate();
        }
        assert!(r.u.take_failed().is_empty());
        assert!(r.u.region(SET, 0, Layer::Base).is_some());

        r.dev.refuse_stage = true;
        r.u.frame(SET, 1, vec![on(Layer::Base, BOX)]);
        r.flush_separate();
        r.dev.refuse_stage = false;
        r.flush_separate();
        assert_eq!(r.u.take_failed().len(), 1);
        assert_eq!(r.u.region(SET, 1, Layer::Base), None);
    }

    /// A refused stage of a middle frame is caught while streaming, not when the pages are made.
    #[test]
    fn a_refused_stage_is_noticed_before_the_pages() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        for i in 0..4 {
            r.dev.refuse_stage = i == 1;
            r.u.frame(SET, i, vec![on(Layer::Base, BOX)]);
            r.flush_safe();
            assert_eq!(r.u.take_failed().len(), usize::from(i == 1), "after frame {i}");
            if i >= 1 {
                assert_eq!(r.u.region(SET, i, Layer::Base), None, "a failed set draws nothing (frame {i})");
            }
        }
    }

    /// Slots of finished stages must not pile up in a set that left `binding`.
    #[test]
    fn a_stages_slot_is_released_once_its_batch_ran() {
        let mut r = Rig::new();
        r.u.create(SET, &Plan { frames: 64, ..plan() }).unwrap();
        for i in 0..64 {
            r.u.frame(SET, i, vec![on(Layer::Base, BOX)]);
            r.flush_safe();
        }
        for _ in 0..4 {
            r.flush_safe();
        }
        assert_eq!(r.u.sets[&SET].copies.len(), 0, "copy outcomes kept after 64 frames and idle flushes");
    }

    /// `BOX` and `WIDE` start at x = y or at the origin and `WIDE` has w != h; a swapped axis in a copy, its source rect
    /// or the region's offset shows only on a rect like this.
    #[test]
    fn a_rect_away_from_the_origin_lands_at_cell_plus_offset_and_is_served_from_there() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let odd = Rect { x: 5, y: 2, w: 3, h: 1 };
        r.u.frame(SET, 2, vec![on(Layer::Base, odd)]);
        let log = r.flush_safe();
        assert_eq!(log, seq(vec![vec![Ev::Create(Usage::Canvas, [32, 8])], staged(odd, [16, 0])]));
        let g = r.u.region(SET, 2, Layer::Base).unwrap();
        assert_eq!((g.rect, g.at), (Rect { x: 21, y: 2, w: 3, h: 1 }, [5, 2]), "the rect inside the canvas, its offset in the frame");
    }

    /// A copy the device fails (a stage that cannot be copied from, a canvas that cannot be copied to) writes nothing,
    /// whatever the textures were made with.
    #[test]
    fn a_copy_the_device_fails_fails_the_set_while_streaming() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        r.u.frame(SET, 0, vec![on(Layer::Base, BOX)]);
        r.flush_safe();
        assert!(r.u.take_failed().is_empty());
        r.dev.fail_copy = true;
        r.u.frame(SET, 1, vec![on(Layer::Base, BOX)]);
        r.flush_safe();
        assert_eq!(r.u.take_failed().len(), 1);
        assert_eq!(r.u.region(SET, 1, Layer::Base), None);
    }

    #[test]
    fn a_page_copy_the_device_fails_fails_the_set_before_its_page_is_served() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            r.u.frame(SET, i, vec![on(Layer::Base, BOX)]);
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            boxes.push(b);
        }
        r.flush_safe();
        r.u.complete(SET, Arc::new(SheetLayout::pack(&boxes, 4096, MAX_PAGE_BYTES).unwrap()), None);
        r.dev.fail_copy = true;
        r.u.page(SET, 0).unwrap();
        r.flush_safe();
        assert_eq!(r.u.take_failed().len(), 1);
        assert_eq!(r.u.region(SET, 2, Layer::Base), None, "no page of garbage, no canvas either");
    }

    #[test]
    fn a_page_copy_that_succeeds_leaves_nothing_pending_once_its_page_is_bound() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            r.u.frame(SET, i, vec![on(Layer::Base, BOX)]);
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            boxes.push(b);
        }
        r.flush_safe();
        r.u.complete(SET, Arc::new(SheetLayout::pack(&boxes, 4096, MAX_PAGE_BYTES).unwrap()), None);
        r.u.page(SET, 0).unwrap();
        r.flush_safe();
        assert!(r.u.take_failed().is_empty());
        assert_eq!(r.u.sets[&SET].copies.len(), 0);
        assert!(r.u.region(SET, 2, Layer::Base).is_some());
    }

    /// With the page bound before its copies ran, a copy that then fails still fails the set.
    #[test]
    fn a_page_bound_mid_batch_still_reports_its_failed_copy() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            r.u.frame(SET, i, vec![on(Layer::Base, BOX)]);
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            boxes.push(b);
        }
        r.flush_safe();
        r.u.complete(SET, Arc::new(SheetLayout::pack(&boxes, 4096, MAX_PAGE_BYTES).unwrap()), None);
        r.dev.fail_copy = true;
        r.u.page(SET, 0).unwrap();
        // The batch is [Create(page), copies]; the main thread flushes after the render thread ran the Create only.
        let mut ops = r.u.next_batch();
        let at = ops.iter().position(|o| matches!(o, Op::Create { usage: Usage::Page, .. })).unwrap() + 1;
        let rest = ops.split_off(at);
        r.dev.run(ops);
        r.u.bind_created();
        r.dev.run(rest);
        let mut failed = Vec::new();
        for _ in 0..6 {
            r.flush_separate();
            failed.extend(r.u.take_failed());
        }
        assert_eq!(failed.len(), 1, "the failed page copy was never reported");
        assert_eq!(r.u.region(SET, 2, Layer::Base), None);
    }

    /// With the page bound before its copies ran, the slots are released once every copy is done.
    #[test]
    fn a_page_bound_mid_batch_releases_its_copy_slots_once_they_ran() {
        let mut r = Rig::new();
        r.u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            r.u.frame(SET, i, vec![on(Layer::Base, BOX)]);
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            boxes.push(b);
        }
        r.flush_safe();
        r.u.complete(SET, Arc::new(SheetLayout::pack(&boxes, 4096, MAX_PAGE_BYTES).unwrap()), None);
        r.dev.fail_copy = false;
        r.u.page(SET, 0).unwrap();
        // The batch is [Create(page), copies]; the main thread flushes after the render thread ran the Create only.
        let mut ops = r.u.next_batch();
        let at = ops.iter().position(|o| matches!(o, Op::Create { usage: Usage::Page, .. })).unwrap() + 1;
        let rest = ops.split_off(at);
        r.dev.run(ops);
        r.u.bind_created();
        r.dev.run(rest);
        let mut failed = Vec::new();
        for _ in 0..6 {
            r.flush_separate();
            failed.extend(r.u.take_failed());
        }
        assert!(failed.is_empty());
        assert_eq!(r.u.sets[&SET].copies.len(), 0);
        assert!(r.u.region(SET, 2, Layer::Base).is_some());
    }
}
