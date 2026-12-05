//! The RenderingDevice upload route (Forward+, Mobile).
//!
//! Every RenderingDevice call is an owned [`Op`] queued on the main thread; `flush` hands the game frame's ops to the
//! render thread as one batch through `RenderingServer::call_on_render_thread`, because Godot rejects RenderingDevice
//! calls from the main thread when rendering runs on its own thread. Texture RIDs come back through [`Slot`]s; each
//! drawable texture is a `Texture2Drd` bound on the main thread once its slot holds a RID.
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

use godot::builtin::{Callable, Color, PackedByteArray, Rid, RustCallable, Variant, Vector3};
use godot::classes::rendering_device::{DataFormat, Limit, TextureType, TextureUsageBits};
use godot::classes::{RdTextureFormat, RdTextureView, RenderingDevice, RenderingServer, Texture2Drd};
use godot::obj::{Gd, NewGd, Singleton};
use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{FlushReport, LayerPixels, Page, PageLayout, Plan, SetId, TextureRef, UploadError, Uploader};

use crate::sheet::{Finished, Retired, canvas_grid, cell_rect, cropped};

/// A texture RID made by an op that runs later on the render thread; 0 until then.
pub type Slot = Arc<AtomicU64>;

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
    /// An RGBA8 texture of `w`×`h`; its RID goes into `slot`.
    Create { slot: Slot, w: u32, h: u32, usage: Usage },
    /// The whole texture's pixels (RGBA8, `w * h * 4` bytes).
    Update { slot: Slot, bytes: Arc<[u8]> },
    /// `rect` of `src` to `to` (top-left) in `dst`.
    Copy { src: Slot, dst: Slot, rect: Rect, to: [i32; 2] },
    /// The whole `w`×`h` texture to transparent.
    Clear { slot: Slot, w: u32, h: u32 },
    Free { slot: Slot },
}

impl Op {
    /// The bytes the upload budget charges: pixel bytes created, written, copied or cleared; 0 for `Free`.
    pub fn bytes(&self) -> usize {
        let px = |w: u32, h: u32| w as usize * h as usize * 4;
        match self {
            Op::Create { w, h, .. } | Op::Clear { w, h, .. } => px(*w, *h),
            Op::Update { bytes, .. } => bytes.len(),
            Op::Copy { rect, .. } => px(rect.w.max(0) as u32, rect.h.max(0) as u32),
            Op::Free { .. } => 0,
        }
    }

    fn run(self, device: &mut Gd<RenderingDevice>, view: &Gd<RdTextureView>) {
        let rid = |slot: &Slot| Rid::new(slot.load(Ordering::Acquire));
        match self {
            Op::Create { slot, w, h, usage } => {
                let mut format = RdTextureFormat::new_gd();
                format.set_format(DataFormat::R8G8B8A8_UNORM);
                format.set_texture_type(TextureType::TYPE_2D);
                format.set_width(w);
                format.set_height(h);
                format.set_usage_bits(usage.bits());
                let created = device.texture_create(&format, view);
                slot.store(created.to_u64(), Ordering::Release);
            }
            Op::Update { slot, bytes } => {
                device.texture_update(rid(&slot), 0, &PackedByteArray::from(&bytes[..]));
            }
            Op::Copy { src, dst, rect, to } => {
                let from = Vector3::new(rect.x as f32, rect.y as f32, 0.0);
                let to = Vector3::new(to[0] as f32, to[1] as f32, 0.0);
                let size = Vector3::new(rect.w as f32, rect.h as f32, 1.0);
                device.texture_copy(rid(&src), rid(&dst), from, to, size, 0, 0, 0, 0);
            }
            Op::Clear { slot, .. } => {
                device.texture_clear(rid(&slot), Color::from_rgba(0.0, 0.0, 0.0, 0.0), 0, 1, 0, 1);
            }
            Op::Free { slot } => {
                // The `Texture2Drd` wrapping it is freed first; skip the RID if that already took it with it.
                let rid = rid(&slot);
                if rid.is_valid() && device.texture_is_valid(rid) {
                    device.free_rid(rid);
                }
            }
        }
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

/// One game frame's ops, run on the render thread in one call; times itself.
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
    fn invoke(&mut self, _args: &[&Variant]) -> Variant {
        let started = Instant::now();
        let ops = std::mem::take(&mut *self.ops.lock().unwrap_or_else(|e| e.into_inner()));
        if let Some(mut device) = RenderingServer::singleton().get_rendering_device() {
            let view = RdTextureView::new_gd();
            for op in ops {
                op.run(&mut device, &view);
            }
        }
        self.timing.add(started.elapsed().as_secs_f64() * 1e3, self.bytes);
        Variant::nil()
    }
}

/// A drawable texture: the device texture in `slot` and the `Texture2Drd` canvas items draw it through.
struct Texture {
    slot: Slot,
    handle: Gd<Texture2Drd>,
    /// The `Texture2Drd`'s RenderingServer RID, fetched at creation so it stays the same when the device texture is
    /// bound (binding replaces the placeholder behind it on the render thread).
    rid: Rid,
    bound: bool,
}

impl Texture {
    /// Queues the device texture's creation and makes its `Texture2Drd`.
    fn new(ops: &mut Vec<Op>, size: [u32; 2], usage: Usage) -> Texture {
        let slot = Slot::default();
        ops.push(Op::Create { slot: slot.clone(), w: size[0], h: size[1], usage });
        let handle = Texture2Drd::new_gd();
        let rid = handle.get_rid();
        Texture { slot, handle, rid, bound: false }
    }

    /// Binds the device texture once its creation ran; whether it is bound.
    fn bind(&mut self) -> bool {
        if !self.bound {
            let rid = self.slot.load(Ordering::Acquire);
            if rid != 0 {
                self.handle.set_texture_rd_rid(Rid::new(rid));
                self.bound = true;
            }
        }
        self.bound
    }

    fn reference(&self) -> TextureRef {
        TextureRef(self.rid.to_u64())
    }

    /// Frees both: dropping the `Texture2Drd` frees its RenderingServer texture now, then the queued op the device
    /// texture, in that order on the render thread.
    fn free(self, ops: &mut Vec<Op>) {
        drop(self.handle);
        ops.push(Op::Free { slot: self.slot });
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
        })
    }

    fn mark_binding(&mut self, set: SetId) {
        if !self.binding.contains(&set) {
            self.binding.push(set);
        }
    }

    /// Binds what the render thread created; once every page of a completed set is bound, its canvas is rebound away
    /// and freed by the next flush. Returns whether `set` still waits for a binding.
    fn bind(set: &mut Set, retired: &mut Retired<Texture>) -> bool {
        let mut waiting = false;
        if let Some(canvas) = &mut set.canvas {
            for texture in canvas.textures.iter_mut().flatten() {
                waiting |= !texture.bind();
            }
        }
        for page in set.pages.iter_mut().flatten().filter(|p| !p.bound) {
            // Binds every texture that is ready, not just up to the first that is not.
            page.bound = true;
            for texture in page.textures.iter_mut().flatten() {
                page.bound &= texture.bind();
            }
            waiting |= !page.bound;
        }
        if set.finished.is_some() && set.pages.iter().all(|p| p.as_ref().is_some_and(|p| p.bound)) {
            if let Some(canvas) = set.canvas.take() {
                canvas.textures.into_iter().flatten().for_each(|t| retired.rebound(t));
            }
            waiting = false;
        }
        waiting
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

    /// Queues the canvas (one cleared texture per layer of the plan, every frame uncropped) and the scratch.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        let canvas = match canvas_grid(plan.frames, plan.size, self.max_texture_size)? {
            None => None,
            Some(grid) => {
                let [w, h] = grid.size(plan.size);
                let mut textures: Layers = Default::default();
                for &layer in plan.layers {
                    let texture = Texture::new(&mut self.ops, [w, h], Usage::Canvas);
                    self.ops.push(Op::Clear { slot: texture.slot.clone(), w, h });
                    textures[layer as usize] = Some(texture);
                }
                let scratch = Slot::default();
                self.ops.push(Op::Create { slot: scratch.clone(), w: plan.size[0], h: plan.size[1], usage: Usage::Scratch });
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
        };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        self.mark_binding(set);
        Ok(())
    }

    /// Per layer: the frame into the scratch, then the scratch into the frame's canvas cell.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set) else { return };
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
            self.ops.push(Op::Free { slot });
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
        let Some(s) = self.sets.get_mut(&set) else { return Ok(()) };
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
    /// its `crop` after), once the canvas is bound and the frame was sent.
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<(TextureRef, Rect)> {
        let s = self.sets.get(&set)?;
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
        if let Some(s) = self.sets.remove(&set) {
            self.release(s);
        }
    }

    /// Frees what free-after-rebind allows, sends the game frame's ops as one render-thread batch, then binds what the
    /// render thread created (in `safe`, this batch's textures already). Reports the batches that finished since the
    /// last flush: their summed render-thread time and bytes (in `safe`, this flush's own batch).
    fn flush(&mut self) -> FlushReport {
        for texture in self.retired.due() {
            texture.free(&mut self.ops);
        }
        if !self.ops.is_empty() {
            let ops = std::mem::take(&mut self.ops);
            let bytes = ops.iter().map(Op::bytes).sum();
            let batch = Batch { ops: Mutex::new(ops), bytes, timing: self.timing.clone() };
            RenderingServer::singleton().call_on_render_thread(&Callable::from_custom(batch));
        }
        let (sets, retired) = (&mut self.sets, &mut self.retired);
        self.binding.retain(|id| sets.get_mut(id).is_some_and(|s| Self::bind(s, retired)));
        match self.timing.take() {
            Some((ms, bytes)) => FlushReport { batch_ms: Some(ms), bytes },
            None => FlushReport::default(),
        }
    }
}

impl RdUploader {
    /// Retires a removed set's drawable textures and frees its scratch.
    fn release(&mut self, s: Set) {
        if let Some(mut canvas) = s.canvas {
            if let Some(slot) = canvas.scratch.take() {
                self.ops.push(Op::Free { slot });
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
    fn ops_are_charged_their_pixel_bytes() {
        let slot = Slot::default;
        assert_eq!(Op::Create { slot: slot(), w: 10, h: 20, usage: Usage::Canvas }.bytes(), 800);
        assert_eq!(Op::Clear { slot: slot(), w: 10, h: 20 }.bytes(), 800);
        assert_eq!(Op::Update { slot: slot(), bytes: vec![0; 64].into() }.bytes(), 64);
        let rect = Rect { x: 5, y: 5, w: 3, h: 2 };
        assert_eq!(Op::Copy { src: slot(), dst: slot(), rect, to: [0, 0] }.bytes(), 24);
        assert_eq!(Op::Free { slot: slot() }.bytes(), 0);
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
