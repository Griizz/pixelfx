//! The RenderingServer upload route (Compatibility), on the main thread.
//!
//! While a set streams, each frame of each layer it draws on is a texture of its own (`Image::create_from_data` +
//! `texture_2d_create`). The baker assembles the packed sheet's pages on a worker and hands them to `complete`;
//! `page` makes a page's texture and retires the frame textures of its cells, which free-after-rebind frees once no
//! canvas item can still point at them. No empty sheet is created ahead: on Compatibility that costs a GL texture per
//! set at request time.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use godot::builtin::{PackedByteArray, Rid};
use godot::classes::image::Format;
use godot::classes::{Image, RenderingServer};
use godot::obj::Singleton;
use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{FlushReport, LayerPixels, PageFormat, Plan, Region, SetId, SheetLayout, TextureRef, UploadError, Uploader, free_later};

use crate::sheet::Retired;

/// The largest finished-sheet page one `page` call creates.
pub const MAX_PAGE_BYTES: usize = 1024 * 1024;

/// The largest texture side every Compatibility device takes: the `GL_MAX_TEXTURE_SIZE` minimum of OpenGL ES 3.0 and
/// WebGL 2. Godot reports no device limit without a RenderingDevice.
pub const MAX_TEXTURE_SIZE: u32 = 2048;

/// Texture RIDs of one frame, indexed by `Layer as usize`.
type Layers = [Option<Rid>; 4];

struct Set {
    /// Per frame once sent: its drawn box per layer (indexed by `Layer as usize`).
    boxes: Vec<Option<[Option<Rect>; 4]>>,
    /// Per frame: its streaming textures, each until the page of its cell exists.
    frames: Vec<Layers>,
    sheet: Option<Arc<SheetLayout>>,
    /// Per sheet page: the CPU pixels `complete` passed, until `page` makes them a texture.
    cpu: Vec<Option<Vec<u8>>>,
    /// Per sheet page, once `page` made it.
    pages: Vec<Option<Rid>>,
    /// Godot refused one of its frame textures: it draws nothing and makes no more textures.
    refused: bool,
}

/// The RenderingServer uploader. Main thread only.
#[derive(Default)]
pub struct RsUploader {
    sets: HashMap<SetId, Set>,
    retired: Retired<Rid>,
    /// Main-thread ms and bytes of texture work since the last flush, and whether there was any.
    work_ms: f64,
    bytes: usize,
    worked: bool,
    /// Sets with a refused frame texture, for `take_failed`.
    failed: Vec<(SetId, UploadError)>,
}

/// Where a frame's layer is in the texture of its drawn rect `rect` (canvas coordinates): all of it, `rect` being its
/// offset from the canvas origin.
fn frame_region(texture: TextureRef, rect: Rect) -> Region {
    Region { texture, rect: Rect { x: 0, y: 0, ..rect }, at: [rect.x, rect.y] }
}

/// One RGBA8 texture of `w`×`h` from `bytes`; `None` if Godot refused it (it logs why).
fn texture(w: u32, h: u32, bytes: &[u8]) -> Option<Rid> {
    let image = Image::create_from_data(w as i32, h as i32, false, Format::RGBA8, &PackedByteArray::from(bytes))?;
    let rid = RenderingServer::singleton().texture_2d_create(&image);
    rid.is_valid().then_some(rid)
}

fn rids(layers: Layers) -> impl Iterator<Item = Rid> {
    layers.into_iter().flatten()
}

impl RsUploader {
    pub fn new() -> RsUploader {
        RsUploader::default()
    }

    fn charge(&mut self, started: Instant, bytes: usize) {
        self.work_ms += started.elapsed().as_secs_f64() * 1e3;
        self.bytes += bytes;
        self.worked = true;
    }

    fn release(&mut self, s: Set) {
        free_later(s.cpu);
        let textures = s.frames.into_iter().flat_map(rids).chain(s.pages.into_iter().flatten());
        textures.for_each(|rid| self.retired.retire(rid));
    }
}

impl Uploader for RsUploader {
    fn needs_cpu_atlas(&self) -> bool {
        true
    }

    fn max_texture_size(&self) -> u32 {
        MAX_TEXTURE_SIZE
    }

    fn max_page_bytes(&self) -> usize {
        MAX_PAGE_BYTES
    }

    /// Creates nothing: frames become textures as they arrive.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        if plan.size[0] > MAX_TEXTURE_SIZE || plan.size[1] > MAX_TEXTURE_SIZE {
            return Err(UploadError::TooLarge);
        }
        let s = Set {
            boxes: vec![None; plan.frames],
            frames: vec![[None; 4]; plan.frames],
            sheet: None,
            cpu: Vec::new(),
            pages: Vec::new(),
            refused: false,
        };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        Ok(())
    }

    /// One `Image::create_from_data` + `texture_2d_create` per layer the frame draws on, of its drawn rect's size. The
    /// pixels go to `free_later`: once the page assembly let go of them this is their last reference, and freeing it
    /// here costs up to milliseconds.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return free_later(layers) };
        let started = Instant::now();
        let mut textures: Layers = [None; 4];
        let mut boxes = [None; 4];
        let mut bytes = 0;
        let mut refused = false;
        for pixels in &layers {
            boxes[pixels.layer as usize] = Some(pixels.rect);
            match texture(pixels.rect.w as u32, pixels.rect.h as u32, &pixels.bytes) {
                Some(rid) => textures[pixels.layer as usize] = Some(rid),
                None => refused = true,
            }
            bytes += pixels.bytes.len();
        }
        free_later(layers);
        if refused {
            // A frame missing a layer would draw partly; the whole set is reported failed instead.
            s.refused = true;
            rids(textures).for_each(|rid| self.retired.retire(rid));
            self.failed.push((set, UploadError::Device(format!("texture_2d_create refused frame {index} of {set:?}"))));
        } else {
            s.frames[index] = textures;
            s.boxes[index] = Some(boxes);
        }
        self.charge(started, bytes);
    }

    /// Keeps the layout and the CPU pages for `page`; creates nothing. The worker-allocated list of pages goes to
    /// `free_later` (see `RdUploader::frame`).
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, pages: Option<Vec<Vec<u8>>>) {
        let Some(s) = self.sets.get_mut(&set) else { return free_later(pages) };
        s.cpu = match pages {
            Some(mut pages) => {
                let cpu = pages.drain(..).map(Some).collect();
                free_later(pages);
                cpu
            }
            None => vec![None; sheet.pages.len()],
        };
        s.pages = vec![None; sheet.pages.len()];
        s.sheet = Some(sheet);
    }

    /// One `Image::create_from_data` + `texture_2d_create` for sheet page `index`; its cells switch to it at once and
    /// their streaming textures are retired. The CPU page goes to `free_later`.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let Some(s) = self.sets.get_mut(&set) else { return Ok(()) };
        let Some(sheet) = &s.sheet else { return Ok(()) };
        let page = sheet.pages[index];
        if page.format != PageFormat::Rgba8 {
            // emission pages are not made yet
            return Ok(());
        }
        let started = Instant::now();
        let pixels = s.cpu[index].take().unwrap_or_default();
        let bytes = pixels.len();
        let made = texture(page.size[0], page.size[1], &pixels);
        free_later(pixels);
        let Some(rid) = made else {
            self.charge(started, bytes);
            return Err(UploadError::Device(format!("texture_2d_create refused page {index} of {set:?}")));
        };
        for (frame, _) in sheet.cells_on(index) {
            if let Some(old) = s.frames[frame][page.layer as usize].take() {
                self.retired.retire(old);
            }
        }
        s.pages[index] = Some(rid);
        self.charge(started, bytes);
        Ok(())
    }

    /// The sheet cell once its page exists; before that the frame's own texture, which holds just its drawn rect. Empty
    /// for a layer the frame draws nothing on.
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region> {
        let s = self.sets.get(&set).filter(|s| !s.refused)?;
        if let Some(sheet) = &s.sheet {
            let Some(c) = sheet.cell(index, layer) else { return (index < sheet.frames()).then_some(Region::EMPTY) };
            if let Some(rid) = s.pages[c.page] {
                let rect = Rect { x: c.at[0] as i32, y: c.at[1] as i32, w: c.rect.w, h: c.rect.h };
                return Some(Region { texture: TextureRef(rid.to_u64()), rect, at: [c.rect.x, c.rect.y] });
            }
        }
        let Some(b) = s.boxes.get(index)?.as_ref()?[layer as usize] else { return Some(Region::EMPTY) };
        let rid = s.frames[index][layer as usize]?;
        Some(frame_region(TextureRef(rid.to_u64()), b))
    }

    fn free(&mut self, set: SetId) {
        self.failed.retain(|&(s, _)| s != set);
        if let Some(s) = self.sets.remove(&set) {
            self.release(s);
        }
    }

    /// Frees the textures free-after-rebind allows, then reports the main-thread time of every texture creation and
    /// free since the last flush as the batch, with the bytes created; `batch_ms` is `None` when there was none.
    fn flush(&mut self) -> FlushReport {
        let started = Instant::now();
        let due = self.retired.due();
        if !due.is_empty() {
            let mut server = RenderingServer::singleton();
            due.into_iter().for_each(|rid| server.free_rid(rid));
            self.charge(started, 0);
        }
        if !std::mem::take(&mut self.worked) {
            return FlushReport::default();
        }
        let report = FlushReport { batch_ms: Some(self.work_ms), bytes: self.bytes };
        (self.work_ms, self.bytes) = (0.0, 0);
        report
    }

    fn take_failed(&mut self) -> Vec<(SetId, UploadError)> {
        std::mem::take(&mut self.failed)
    }
}

impl Drop for RsUploader {
    /// Frees every texture at once: the owner drops the uploader only once nothing draws its textures any more.
    fn drop(&mut self) {
        let mut server = RenderingServer::singleton();
        let sets = self.sets.drain().map(|(_, s)| s);
        let textures = sets.flat_map(|s| s.frames.into_iter().flat_map(rids).chain(s.pages.into_iter().flatten()));
        textures.chain(self.retired.drain()).for_each(|rid| server.free_rid(rid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_texture_holds_only_its_rect_and_the_region_puts_it_back_at_the_rects_offset() {
        let rect = Rect { x: 40, y: 25, w: 3, h: 2 };
        let region = frame_region(TextureRef(9), rect);
        assert_eq!(region, Region { texture: TextureRef(9), rect: Rect { x: 0, y: 0, w: 3, h: 2 }, at: [40, 25] });
        assert!(!region.is_empty());
    }
}
