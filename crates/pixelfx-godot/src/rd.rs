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
//! A set streams into a canvas: one texture per layer holding every frame uncropped, filled through a scratch texture
//! of one frame (`texture_update` into the scratch, `texture_copy` into the frame's cell), so no upload is larger than
//! a frame. Once complete, each page of the finished sheet is a new texture filled by GPU copies of the cropped cells
//! from the canvas; when every page is bound the canvas is freed.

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
    FlushReport, LayerPixels, Page, PageLayout, Plan, SetId, TextureRef, UploadError, Uploader, free_later,
};

use crate::sheet::{Finished, Retired, canvas_grid, cell_rect, cropped};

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

/// The largest finished-sheet page one `page` call creates, per layer.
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

/// The uncropped streaming textures of a set and the scratch its frames pass through.
struct Canvas {
    grid: PageLayout,
    textures: Layers,
    scratch: Option<Slot>,
}

struct PageTextures {
    textures: Layers,
    bound: bool,
}

struct Set {
    size: [u32; 2],
    layers: &'static [Layer],
    canvas: Option<Canvas>,
    /// Which frames reached the canvas.
    sent: Vec<bool>,
    finished: Option<Finished>,
    /// Per layout entry, once `page` created it.
    pages: Vec<Option<PageTextures>>,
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

    /// Binds what the render thread created; once every page of a completed set is bound, its canvas is rebound away
    /// and freed by the next flush. Returns whether `set` still waits for a binding; `None` once the device refused
    /// one of its textures (the canvas, its scratch or a page).
    fn bind(set: &mut Set, retired: &mut Retired<Texture>) -> Option<bool> {
        let mut waiting = false;
        if let Some(canvas) = &mut set.canvas {
            for texture in canvas.textures.iter_mut().flatten() {
                waiting |= !texture.bind()?;
            }
            // The scratch is made after the canvas in the same batch; frames reach the canvas only through it.
            match canvas.scratch.as_ref().map(|s| s.load(Ordering::Acquire)) {
                Some(REFUSED) => return None,
                Some(0) => waiting = true,
                _ => {}
            }
        }
        for page in set.pages.iter_mut().flatten().filter(|p| !p.bound) {
            // Binds every texture that is ready, not just up to the first that is not.
            page.bound = true;
            for texture in page.textures.iter_mut().flatten() {
                page.bound &= texture.bind()?;
            }
            waiting |= !page.bound;
        }
        if set.finished.is_some() && set.pages.iter().all(|p| p.as_ref().is_some_and(|p| p.bound)) {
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

    /// The canvas, one texture per layer of the plan, and the scratch: `create`'s textures.
    fn create_bytes(&self, plan: &Plan) -> usize {
        let px = |[w, h]: [u32; 2]| w as usize * h as usize * 4;
        match canvas_grid(plan.frames, plan.size, self.max_texture_size) {
            Ok(Some(grid)) => px(grid.size(plan.size)) * plan.layers.len() + px(plan.size),
            Ok(None) | Err(_) => 0,
        }
    }

    /// Queues the canvas (one texture per layer of the plan, every frame uncropped) and the scratch. The canvas is not
    /// cleared: `frame` writes a cell whole before `region` returns it or `page` copies from it, and no other cell is
    /// ever read.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        let canvas = match canvas_grid(plan.frames, plan.size, self.max_texture_size)? {
            None => None,
            Some(grid) => {
                let [w, h] = grid.size(plan.size);
                let mut textures: Layers = Default::default();
                for &layer in plan.layers {
                    textures[layer as usize] = Some(Texture::new(&mut self.ops, [w, h], Usage::Canvas));
                }
                let scratch = Slot::default();
                self.ops.push(Op::Create { slot: scratch.clone(), drawable: None, w: plan.size[0], h: plan.size[1], usage: Usage::Scratch });
                Some(Canvas { grid, textures, scratch: Some(scratch) })
            }
        };
        let s = Set {
            size: plan.size,
            layers: plan.layers,
            canvas,
            sent: vec![false; plan.frames],
            finished: None,
            pages: Vec::new(),
            refused: false,
        };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        self.mark_binding(set);
        Ok(())
    }

    /// Per layer: the frame into the scratch, then the scratch into the frame's canvas cell.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return free_later(layers) };
        let Some(canvas) = &s.canvas else { return };
        let Some(scratch) = &canvas.scratch else { return };
        let cell = cell_rect(index, canvas.grid.cols, s.size);
        for pixels in layers {
            let Some(texture) = &canvas.textures[pixels.layer as usize] else { continue };
            let rect = Rect { x: 0, y: 0, w: pixels.w as i32, h: pixels.h as i32 };
            self.ops.push(Op::Update { slot: scratch.clone(), bytes: pixels.bytes });
            self.ops.push(Op::Copy { src: scratch.clone(), dst: texture.slot.clone(), rect, to: [cell.x, cell.y] });
        }
        s.sent[index] = true;
    }

    /// Records the crop and page layout and frees the scratch (a `Free`, charged 0); queues no texture work.
    fn complete(&mut self, set: SetId, crop: Rect, _pages: Option<Vec<Page>>) {
        let Some(s) = self.sets.get_mut(&set) else { return };
        let finished = Finished::new(s.sent.len(), crop, self.max_texture_size, MAX_PAGE_BYTES);
        s.pages = finished.pages.iter().map(|_| None).collect();
        if let Some(slot) = s.canvas.as_mut().and_then(|c| c.scratch.take()) {
            self.ops.push(Op::Free { slot, drawable: None });
        }
        // Nothing drawn: no page will replace the canvas.
        if finished.pages.is_empty()
            && let Some(canvas) = s.canvas.take()
        {
            canvas.textures.into_iter().flatten().for_each(|t| self.retired.retire(t));
        }
        s.finished = Some(finished);
    }

    /// Per layer of the plan: the page texture, then a GPU copy of each of its frames' cropped cells from the canvas.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return Ok(()) };
        let (Some(finished), Some(canvas)) = (&s.finished, &s.canvas) else { return Ok(()) };
        let layout = finished.pages[index];
        let cell = finished.cell();
        let mut textures: Layers = Default::default();
        for &layer in s.layers {
            let Some(source) = &canvas.textures[layer as usize] else { continue };
            let page = Texture::new(&mut self.ops, layout.size(cell), Usage::Page);
            for k in 0..layout.frames {
                let rect = cropped(cell_rect(layout.first_frame + k, canvas.grid.cols, s.size), finished.crop);
                let to = cell_rect(k, layout.cols, cell);
                self.ops.push(Op::Copy { src: source.slot.clone(), dst: page.slot.clone(), rect, to: [to.x, to.y] });
            }
            textures[layer as usize] = Some(page);
        }
        s.pages[index] = Some(PageTextures { textures, bound: false });
        self.mark_binding(set);
        Ok(())
    }

    /// The page cell once the frame's page is bound; before that the canvas cell (the whole frame before `complete`,
    /// its `crop` after), once the canvas is bound and the frame was sent. Nothing for a set with a refused texture.
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<(TextureRef, Rect)> {
        let s = self.sets.get(&set).filter(|s| !s.refused)?;
        let crop = match &s.finished {
            Some(finished) => {
                let (page, rect) = finished.locate(index)?;
                if let Some(page) = &s.pages[page]
                    && page.bound
                {
                    return page.textures[layer as usize].as_ref().map(|t| (t.reference(), rect));
                }
                Some(finished.crop)
            }
            None => None,
        };
        let canvas = s.canvas.as_ref()?;
        let texture = canvas.textures[layer as usize].as_ref().filter(|t| t.bound && s.sent[index])?;
        let cell = cell_rect(index, canvas.grid.cols, s.size);
        Some((texture.reference(), crop.map_or(cell, |crop| cropped(cell, crop))))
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
        for texture in self.retired.due() {
            texture.free(&mut self.ops);
        }
        if !self.ops.is_empty() {
            let ops = std::mem::take(&mut self.ops);
            let bytes = ops.iter().map(Op::uploaded).sum();
            let batch = Batch { ops: Mutex::new(ops), bytes, timing: self.timing.clone() };
            RenderingServer::singleton().call_on_render_thread(&Callable::from_custom(batch));
        }
        let (sets, retired, failed) = (&mut self.sets, &mut self.retired, &mut self.failed);
        self.binding.retain(|&id| {
            let Some(s) = sets.get_mut(&id) else { return false };
            Self::bind(s, retired).unwrap_or_else(|| {
                s.refused = true;
                failed.push((id, UploadError::Device(format!("the RenderingDevice refused a texture of {id:?}"))));
                false
            })
        });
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
        for page in s.pages.into_iter().flatten() {
            page.textures.into_iter().flatten().for_each(|t| self.retired.retire(t));
        }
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
}
