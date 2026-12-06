//! The engine side of a bake: the `Uploader` trait the engine implements, and the
//! page geometry of finished sheets shared by both routes and the CPU page assembly.

use std::sync::Arc;

use pixelfx::core::Layer;
use pixelfx::core::math::Rect;

use crate::effect::Plan;

/// The upload route: RenderingDevice (Forward+, Mobile) or RenderingServer (Compatibility).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Rd,
    Rs,
}

/// One sheet set (the up-to-four layer sheets of one look and variant) as the uploader knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SetId(pub u64);

/// An engine texture handle (a Godot RID), kept opaque so the baker stays engine-free.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureRef(pub u64);

/// One layer of one sheet frame: RGBA8, straight alpha, `w * h * 4` bytes.
#[derive(Clone, Debug)]
pub struct LayerPixels {
    pub layer: Layer,
    pub bytes: Arc<[u8]>,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadError {
    /// A single frame is larger than the device's `max_texture_size`.
    TooLarge,
    /// The device refused the operation.
    Device(String),
}

/// What one `flush` reports: the time of the batches that finished since the last report (render-thread time on a
/// route that times one), and the bytes those batches copied from CPU memory into textures. The upload cap learns its
/// ms per MiB from these, so `bytes` counts only the work the time scales with: texture creation without data, GPU
/// copies and frees cost the timer next to nothing (measured in Stage 5) and are left out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlushReport {
    pub batch_ms: Option<f64>,
    pub bytes: usize,
}

/// One finished-sheet page of one layer: a row-major grid of `cols × rows` cells holding
/// frames from `first_frame` on. `bytes` holds the assembled RGBA8 pixels when the
/// uploader needs a CPU atlas, else `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub layer: Layer,
    pub first_frame: usize,
    pub cols: u32,
    pub rows: u32,
    pub bytes: Option<Vec<u8>>,
}

/// Where a run of frames sits on one page: frames `first_frame .. first_frame + frames`,
/// row-major in a `cols × rows` grid of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLayout {
    pub first_frame: usize,
    pub frames: usize,
    pub cols: u32,
    pub rows: u32,
}

impl PageLayout {
    /// The page's size in pixels for cells of `cell` = `[w, h]`.
    pub fn size(&self, cell: [u32; 2]) -> [u32; 2] {
        [self.cols * cell[0], self.rows * cell[1]]
    }

    /// The page's RGBA8 size in bytes for cells of `cell`.
    pub fn bytes(&self, cell: [u32; 2]) -> usize {
        let [w, h] = self.size(cell);
        w as usize * h as usize * 4
    }
}

/// Engine texture operations of the baker, one sheet frame per call so the scheduler
/// charges bytes per frame. Called on the main thread only.
pub trait Uploader {
    /// True: the baker keeps each set's frames until complete and passes CPU pages to `complete`.
    fn needs_cpu_atlas(&self) -> bool;
    /// The device's largest texture side; read once.
    fn max_texture_size(&self) -> u32;
    /// The largest finished-sheet texture one call may create.
    fn max_page_bytes(&self) -> usize;
    /// The bytes `create` would charge the byte budget for `plan`: the pixel bytes of the textures it creates (a
    /// canvas per layer and its scratch on the RenderingDevice route); 0 when it creates none.
    fn create_bytes(&self, plan: &Plan) -> usize;
    /// A bake of `set` begins; `plan` gives its canvas size, frame count and layers. The baker admits it as the
    /// bake's first op under the byte budget, charged `create_bytes(plan)`.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError>;
    /// Sheet frame `index` of `set`, one entry per layer the look draws on.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>);
    /// Every frame of `set` was sent. `crop` is the union of the drawn boxes (canvas coordinates) and the cell size
    /// of the finished sheet; its page layout is `atlas_pages(frames, [crop.w, crop.h], max_texture_size(),
    /// max_page_bytes())`, the same for every layer. `pages` is `Some` iff `needs_cpu_atlas()`: one `Page` per layer
    /// and layout entry. Queues no GPU work: the baker admits each page through `page`.
    fn complete(&mut self, set: SetId, crop: Rect, pages: Option<Vec<Page>>);
    /// Creates the textures of layout entry `index` of `set`, one per layer of its plan; the baker charges it the
    /// entry's bytes times the layer count under the byte budget. Frames switch to a page once it is bound.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError>;
    /// The texture and the rect inside it holding frame `index` of `set` on `layer`; `None` while not resident.
    /// Before `complete` the rect is the whole `plan.size` frame; from `complete` on it is the crop-sized part
    /// (`crop.w × crop.h`), so drawing offsets the rect by `(crop.x, crop.y)` from then on (`Baker::crop`).
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<(TextureRef, Rect)>;
    /// Frees every texture of `set`.
    fn free(&mut self, set: SetId);
    /// Sends this game frame's queued operations; once per game frame.
    fn flush(&mut self) -> FlushReport;
    /// Sets whose textures the device refused since the last call (e.g. an invalid RID from texture creation on the
    /// render thread). The baker tombstones each with `BakeError::Upload(err)` and frees it. Polled once per tick after
    /// `flush`.
    fn take_failed(&mut self) -> Vec<(SetId, UploadError)> {
        Vec::new()
    }
}

/// Packs `frames` cells of size `cell` = `[w, h]` into pages, in frame order.
///
/// Each page is a row-major grid of whole cells with
/// `cols = min(frames, max_texture_size / w)`, narrowed further when one row would
/// exceed `max_page_bytes`, and as many rows as keep the page within both
/// `max_page_bytes` and `max_texture_size`. A page holds at least one frame, so a frame
/// larger than `max_page_bytes` gets a page of its own. The last page is shrunk to its
/// frames. A frame larger than `max_texture_size` on either side is `TooLarge`.
pub fn atlas_pages(
    frames: usize,
    cell: [u32; 2],
    max_texture_size: u32,
    max_page_bytes: usize,
) -> Result<Vec<PageLayout>, UploadError> {
    let [w, h] = cell;
    if w > max_texture_size || h > max_texture_size {
        return Err(UploadError::TooLarge);
    }
    if frames == 0 || w == 0 || h == 0 {
        return Ok(Vec::new());
    }
    let cell_bytes = w as usize * h as usize * 4;
    let per_page_by_bytes = (max_page_bytes / cell_bytes).max(1);
    let cols = frames.min((max_texture_size / w) as usize).min(per_page_by_bytes);
    let rows = ((max_texture_size / h) as usize).min(per_page_by_bytes / cols);
    let per_page = cols * rows;

    let mut pages = Vec::with_capacity(frames.div_ceil(per_page));
    let mut first_frame = 0;
    while first_frame < frames {
        let n = per_page.min(frames - first_frame);
        let page_cols = cols.min(n);
        pages.push(PageLayout {
            first_frame,
            frames: n,
            cols: page_cols as u32,
            rows: n.div_ceil(page_cols) as u32,
        });
        first_frame += n;
    }
    Ok(pages)
}
