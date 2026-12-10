//! The engine side of a bake: the `Uploader` trait the engine implements, the canvas grid of the RenderingDevice
//! route, and the packed layout of finished sheets shared by both routes and the CPU page assembly.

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

/// One layer of one sheet frame: RGBA8, straight alpha, `w * h * 4` bytes. `drawn` is the box (frame coordinates)
/// holding every pixel with alpha > 0, `None` when there is none: the finished sheet keeps only that box.
#[derive(Clone, Debug)]
pub struct LayerPixels {
    pub layer: Layer,
    pub bytes: Arc<[u8]>,
    pub w: u32,
    pub h: u32,
    pub drawn: Option<Rect>,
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

/// Where a run of frames sits in a grid texture: frames `first_frame .. first_frame + frames`, row-major in a
/// `cols × rows` grid of cells. The RenderingDevice route streams whole frames into one such grid (its canvas).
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

/// The widest a finished-sheet page gets: its cells wrap into shelves below this, down to the height `max_page_bytes`
/// and `max_texture_size` allow.
pub const PAGE_WIDTH: u32 = 1024;

/// One texture of a finished sheet: cells of one layer, packed into `size`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetPage {
    pub layer: Layer,
    pub size: [u32; 2],
}

impl SheetPage {
    /// The page's RGBA8 size in bytes.
    pub fn bytes(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize * 4
    }
}

/// Where one frame's layer sits in its finished sheet: its drawn box `rect` (frame coordinates) is copied to `at` on
/// page `page`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetCell {
    pub page: usize,
    pub at: [u32; 2],
    pub rect: Rect,
}

/// A finished sheet: each frame's drawn box per layer, packed into pages of one layer each. A layer a frame draws
/// nothing on has no cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetLayout {
    pub pages: Vec<SheetPage>,
    /// Per frame, indexed by `Layer as usize`.
    cells: Vec<[Option<SheetCell>; 4]>,
}

impl SheetLayout {
    /// Packs `boxes` (per frame, indexed by `Layer as usize`, frame coordinates).
    ///
    /// Each layer in `Layer::ALL` order gets pages of its own; a layer no frame draws on gets none. Its boxes go
    /// tallest first into shelves of pages at most `PAGE_WIDTH` wide (and `max_texture_size` on a side) and
    /// `max_page_bytes` in size; a box larger than that gets a page sized to it. A box larger than `max_texture_size`
    /// on either side is `TooLarge`.
    pub fn pack(boxes: &[[Option<Rect>; 4]], max_texture_size: u32, max_page_bytes: usize) -> Result<SheetLayout, UploadError> {
        let width = PAGE_WIDTH.min(max_texture_size);
        let max_h = max_texture_size.min((max_page_bytes / (width as usize * 4)).min(u32::MAX as usize) as u32);
        let mut sheet = SheetLayout { pages: Vec::new(), cells: vec![[None; 4]; boxes.len()] };
        for layer in Layer::ALL {
            let l = layer as usize;
            let mut items: Vec<(usize, Rect)> =
                boxes.iter().enumerate().filter_map(|(i, b)| b[l].filter(|r| r.w > 0 && r.h > 0).map(|r| (i, r))).collect();
            if items.iter().any(|(_, r)| r.w as u32 > max_texture_size || r.h as u32 > max_texture_size) {
                return Err(UploadError::TooLarge);
            }
            items.sort_by_key(|&(i, r)| (std::cmp::Reverse(r.h), std::cmp::Reverse(r.w), i));
            // The open page: its index, the shelf cursor and the shelf's height.
            let mut open: Option<usize> = None;
            let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
            for (i, r) in items {
                let (w, h) = (r.w as u32, r.h as u32);
                if w > width || h > max_h {
                    sheet.pages.push(SheetPage { layer, size: [w, h] });
                    sheet.cells[i][l] = Some(SheetCell { page: sheet.pages.len() - 1, at: [0, 0], rect: r });
                    continue;
                }
                if open.is_some() && x + w > width {
                    (x, y, row) = (0, y + row, 0);
                }
                if open.is_none() || y + h > max_h {
                    sheet.pages.push(SheetPage { layer, size: [0, 0] });
                    open = Some(sheet.pages.len() - 1);
                    (x, y, row) = (0, 0, 0);
                }
                let page = open.expect("an open page");
                sheet.cells[i][l] = Some(SheetCell { page, at: [x, y], rect: r });
                x += w;
                row = row.max(h);
                let size = &mut sheet.pages[page].size;
                *size = [size[0].max(x), size[1].max(y + row)];
            }
        }
        Ok(sheet)
    }

    /// The cell of frame `index` on `layer`; `None` when the frame draws nothing there or is past the last frame.
    pub fn cell(&self, index: usize, layer: Layer) -> Option<SheetCell> {
        self.cells.get(index)?[layer as usize]
    }

    pub fn frames(&self) -> usize {
        self.cells.len()
    }

    /// The frames with a cell on page `page`, with their cells.
    pub fn cells_on(&self, page: usize) -> impl Iterator<Item = (usize, SheetCell)> + '_ {
        let layer = self.pages[page].layer;
        self.cells.iter().enumerate().filter_map(move |(i, c)| c[layer as usize].filter(|c| c.page == page).map(|c| (i, c)))
    }

    /// Every page's RGBA8 bytes.
    pub fn bytes(&self) -> usize {
        self.pages.iter().map(SheetPage::bytes).sum()
    }
}

/// Where `Uploader::region` finds frame `index` of a layer: `rect` of `texture` holds the frame's drawn box, whose
/// top-left is `at` in frame coordinates. An empty `rect` means the frame draws nothing on that layer (`texture` is
/// then meaningless).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub texture: TextureRef,
    pub rect: Rect,
    pub at: [i32; 2],
}

impl Region {
    pub const EMPTY: Region = Region { texture: TextureRef(0), rect: Rect { x: 0, y: 0, w: 0, h: 0 }, at: [0, 0] };

    pub fn is_empty(&self) -> bool {
        self.rect.w <= 0 || self.rect.h <= 0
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
    /// The bytes `create` would charge the byte budget for `plan`: what a bake that draws on every layer needs of
    /// textures created while it is open (a canvas per layer and its scratch on the RenderingDevice route, though only
    /// layers a frame draws on get a texture); 0 when it creates none.
    fn create_bytes(&self, plan: &Plan) -> usize;
    /// A bake of `set` begins; `plan` gives its canvas size and frame count. The baker admits it as the bake's first
    /// op under the byte budget, charged `create_bytes(plan)`.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError>;
    /// Sheet frame `index` of `set`, one entry per layer that holds pixels in the frame (none for a blank frame), each
    /// with its drawn box. An uploader makes a layer's textures when a frame first has an entry for it.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>);
    /// Every frame of `set` was sent; `sheet` is its packed layout, from the drawn boxes the frames carried and
    /// `max_texture_size()`/`max_page_bytes()`. `pages` is `Some` iff `needs_cpu_atlas()`: the RGBA8 bytes of each of
    /// `sheet.pages`, in order. Queues no GPU work: the baker admits each page through `page`.
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, pages: Option<Vec<Vec<u8>>>);
    /// Creates the texture of `sheet.pages[index]`; the baker charges it the page's bytes under the byte budget. The
    /// cells on it switch to it once it is bound.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError>;
    /// Where frame `index` of `set` is on `layer`; `None` while not resident. The rect holds the frame's drawn box
    /// (from the frame's `drawn` before `complete`, its sheet cell after), and is empty when the frame draws nothing on
    /// `layer`.
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region>;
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

/// Packs `frames` cells of size `cell` = `[w, h]` into grids, in frame order (the RenderingDevice canvas).
///
/// Each grid is row-major with
/// `cols = min(frames, max_texture_size / w)`, narrowed further when one row would
/// exceed `max_page_bytes`, and as many rows as keep it within both
/// `max_page_bytes` and `max_texture_size`. A grid holds at least one frame, so a frame
/// larger than `max_page_bytes` gets a grid of its own. The last grid is shrunk to its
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
