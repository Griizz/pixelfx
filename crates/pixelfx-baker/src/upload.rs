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

/// One layer of one sheet frame, cut to its drawn rect: `rect` (canvas coordinates, so its `x`, `y` are the offset
/// from the canvas origin) is the box of the pixels with alpha > 0, and `bytes` are its RGBA8 pixels, straight alpha,
/// `rect.w * rect.h * 4` of them. A layer a frame draws nothing on has no `LayerPixels`.
///
/// `emit` is the layer's emission over the same `rect`: `PageFormat::R8` pixels (`rect.w * rect.h` bytes, the engine's
/// `emission::layer_emit_in` encoding, decoded by `emission::decode`). It is `None` when nothing in the layer emits in
/// this frame (always for the light layer); an uploader stages it like `bytes`, into R8 textures. Where a texture
/// holds emission for some frames and `None` for others, the others read as zero (no emission).
#[derive(Clone, Debug)]
pub struct LayerPixels {
    pub layer: Layer,
    pub rect: Rect,
    pub bytes: Arc<[u8]>,
    pub emit: Option<Arc<[u8]>>,
}

impl LayerPixels {
    /// The bytes an uploader stages for this layer: the colour pixels and the emission, if any.
    pub fn staged_bytes(&self) -> usize {
        self.bytes.len() + self.emit.as_ref().map_or(0, |e| e.len())
    }
}

/// The pixel format of a texture the baker lays out: what one pixel costs in memory and in the upload budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageFormat {
    /// Colour: four bytes per pixel, straight alpha.
    Rgba8,
    /// Emission: one byte per pixel.
    R8,
}

impl PageFormat {
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            PageFormat::Rgba8 => 4,
            PageFormat::R8 => 1,
        }
    }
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

    /// The page's size in bytes for cells of `cell` in `format`.
    pub fn bytes(&self, cell: [u32; 2], format: PageFormat) -> usize {
        let [w, h] = self.size(cell);
        w as usize * h as usize * format.bytes_per_pixel()
    }
}

/// The widest a finished-sheet page gets: its cells wrap into shelves below this, down to the height `max_page_bytes`
/// and `max_texture_size` allow.
pub const PAGE_WIDTH: u32 = 1024;

/// One texture of a finished sheet: cells of one layer, packed into `size`, in `format`: `Rgba8` for the colour
/// pages, `R8` for the emission pages that accompany them (see `SheetLayout::emit_page`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetPage {
    pub layer: Layer,
    pub size: [u32; 2],
    pub format: PageFormat,
}

impl SheetPage {
    /// The page's size in bytes: `size` times the format's bytes per pixel.
    pub fn bytes(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize * self.format.bytes_per_pixel()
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
///
/// Emission: every colour (`Rgba8`) page whose cells hold emission has a companion `R8` page of the same `layer` and
/// `size`, in which each cell sits at the same `at` as on the colour page (`emit_page` finds it, `emit_cell` gives
/// the cell). The companion holds the frames' `LayerPixels::emit` bytes; cells of frames without emission are zero.
/// `pages` lists the colour pages first (their indices are what `SheetCell::page` and `cell` use), then the emission
/// pages; every entry costs `SheetPage::bytes`, so `bytes()` and the page ops count the emission too.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetLayout {
    pub pages: Vec<SheetPage>,
    /// Per frame, indexed by `Layer as usize`.
    cells: Vec<[Option<SheetCell>; 4]>,
    /// Per page: a colour page's emission page, an emission page's colour page.
    companion: Vec<Option<usize>>,
    /// Per frame, indexed by `Layer as usize`: the frame's own emission, as `with_emission` was told.
    emitting: Vec<[bool; 4]>,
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
        let mut sheet = SheetLayout { pages: Vec::new(), cells: vec![[None; 4]; boxes.len()], companion: Vec::new(), emitting: Vec::new() };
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
                    sheet.pages.push(SheetPage { layer, size: [w, h], format: PageFormat::Rgba8 });
                    sheet.cells[i][l] = Some(SheetCell { page: sheet.pages.len() - 1, at: [0, 0], rect: r });
                    continue;
                }
                if open.is_some() && x + w > width {
                    (x, y, row) = (0, y + row, 0);
                }
                if open.is_none() || y + h > max_h {
                    sheet.pages.push(SheetPage { layer, size: [0, 0], format: PageFormat::Rgba8 });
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
        sheet.companion = vec![None; sheet.pages.len()];
        sheet.emitting = vec![[false; 4]; boxes.len()];
        Ok(sheet)
    }

    /// Adds the emission pages to a packed layout: `emits` (per frame, indexed by `Layer as usize`) says which frames
    /// carry emission on which layer. Every colour page with a cell whose frame emits gets an `R8` companion page of
    /// its size, appended after the colour pages in their order.
    pub fn with_emission(mut self, emits: &[[bool; 4]]) -> SheetLayout {
        for (own, e) in self.emitting.iter_mut().zip(emits) {
            *own = *e;
        }
        for colour in 0..self.pages.len() {
            let page = self.pages[colour];
            if page.format != PageFormat::Rgba8 || self.companion[colour].is_some() {
                continue;
            }
            if self.cells_on(colour).any(|(i, _)| emits.get(i).is_some_and(|e| e[page.layer as usize])) {
                self.pages.push(SheetPage { format: PageFormat::R8, ..page });
                self.companion[colour] = Some(self.pages.len() - 1);
                self.companion.push(Some(colour));
            }
        }
        self
    }

    /// The `R8` emission page that accompanies colour page `colour`; `None` when no cell on it holds emission.
    pub fn emit_page(&self, colour: usize) -> Option<usize> {
        self.companion.get(colour).copied().flatten().filter(|_| self.pages[colour].format == PageFormat::Rgba8)
    }

    /// The colour page an `R8` emission page `emit` accompanies; `None` for a colour page.
    pub fn colour_page(&self, emit: usize) -> Option<usize> {
        self.companion.get(emit).copied().flatten().filter(|_| self.pages[emit].format == PageFormat::R8)
    }

    /// The emission cell of frame `index` on `layer`: the colour cell with `page` set to its emission page, and the
    /// same `at` and `rect`. `None` when the frame draws nothing there or its colour page has no emission page (a
    /// frame without emission on a page that has one still has a cell, zeroed).
    pub fn emit_cell(&self, index: usize, layer: Layer) -> Option<SheetCell> {
        let c = self.cell(index, layer)?;
        Some(SheetCell { page: self.emit_page(c.page)?, ..c })
    }

    /// Whether frame `index` itself carries emission on `layer`, not merely sharing a page with a frame that does.
    pub fn emits(&self, index: usize, layer: Layer) -> bool {
        self.emitting.get(index).is_some_and(|e| e[layer as usize]) && self.emit_cell(index, layer).is_some()
    }

    /// The `Region` of frame `index` on `layer` drawn from `texture`, the texture of the cell's colour page.
    pub fn region(&self, index: usize, layer: Layer, texture: TextureRef) -> Option<Region> {
        let c = self.cell(index, layer)?;
        Some(Region {
            texture,
            rect: Rect { x: c.at[0] as i32, y: c.at[1] as i32, w: c.rect.w, h: c.rect.h },
            at: [c.rect.x, c.rect.y],
            emits: self.emits(index, layer),
        })
    }

    /// The cell of frame `index` on `layer`; `None` when the frame draws nothing there or is past the last frame.
    pub fn cell(&self, index: usize, layer: Layer) -> Option<SheetCell> {
        self.cells.get(index)?[layer as usize]
    }

    pub fn frames(&self) -> usize {
        self.cells.len()
    }

    /// The frames with a cell on page `page`, with their cells (colour page indices; an emission page lists the cells of
    /// its colour page, which sit at the same places).
    pub fn cells_on(&self, page: usize) -> impl Iterator<Item = (usize, SheetCell)> + '_ {
        let layer = self.pages[page].layer;
        let page = self.colour_page(page).unwrap_or(page);
        self.cells.iter().enumerate().filter_map(move |(i, c)| c[layer as usize].filter(|c| c.page == page).map(|c| (i, c)))
    }

    /// Every page's bytes, emission pages included.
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
    /// Whether `texture` carries emission for this region's frame, so the game's glow pass has something to draw.
    pub emits: bool,
}

impl Region {
    pub const EMPTY: Region = Region { texture: TextureRef(0), rect: Rect { x: 0, y: 0, w: 0, h: 0 }, at: [0, 0], emits: false };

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
    /// A bake of `set` begins; `plan` gives its canvas size and frame count. It is an op of the bake under the byte
    /// budget that costs nothing: textures are made by the frames that need them.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError>;
    /// Sheet frame `index` of `set`, one entry per layer that holds pixels in the frame (none for a blank frame), each
    /// cut to its drawn rect, with its `emit` bytes where the layer emits. An uploader makes a layer's textures when a
    /// frame first has an entry for it, and the layer's `R8` emission textures when a frame first has `emit` for it.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>);
    /// Every frame of `set` was sent; `sheet` is its packed layout, from the drawn boxes the frames carried and
    /// `max_texture_size()`/`max_page_bytes()`. `pages` is `Some` iff `needs_cpu_atlas()`: the bytes of each of
    /// `sheet.pages`, in order, `size` times `format`'s bytes per pixel (`SheetPage::bytes`): RGBA8 colour pages and the
    /// `R8` emission pages. Queues no GPU work: the baker admits each page through `page`.
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, pages: Option<Vec<Vec<u8>>>);
    /// Creates the texture of `sheet.pages[index]` (in its `format`; the baker calls it for every page, emission pages
    /// included); the baker charges it the page's bytes under the byte budget. The cells on it switch to it once it is
    /// bound.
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
