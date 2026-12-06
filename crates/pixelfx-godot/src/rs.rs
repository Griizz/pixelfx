//! The RenderingServer upload route (Compatibility), on the main thread.
//!
//! While a set streams, each frame of each layer is a texture of its own (`Image::create_from_data` +
//! `texture_2d_create`). The baker assembles the finished sheet's pages on a worker and hands them to `complete`;
//! `page` makes one texture per layer of a page and retires that page's frame textures, which free-after-rebind frees
//! once no canvas item can still point at them. No empty sheet is created ahead: on Compatibility that costs a GL
//! texture per set at request time.

use std::collections::HashMap;
use std::time::Instant;

use godot::builtin::{PackedByteArray, Rid};
use godot::classes::image::Format;
use godot::classes::{Image, RenderingServer};
use godot::obj::Singleton;
use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{FlushReport, LayerPixels, Page, Plan, SetId, TextureRef, UploadError, Uploader, free_later};

use crate::sheet::{Finished, Retired, cropped};

/// The largest finished-sheet page one `page` call creates, per layer.
pub const MAX_PAGE_BYTES: usize = 1024 * 1024;

/// The largest texture side every Compatibility device takes: the `GL_MAX_TEXTURE_SIZE` minimum of OpenGL ES 3.0 and
/// WebGL 2. Godot reports no device limit without a RenderingDevice.
pub const MAX_TEXTURE_SIZE: u32 = 2048;

/// Texture RIDs of one frame or page, indexed by `Layer as usize`.
type Layers = [Option<Rid>; 4];

struct Set {
    size: [u32; 2],
    /// Per frame: its streaming textures, until its page is bound.
    frames: Vec<Option<Layers>>,
    finished: Option<Finished>,
    /// Per layout entry: the CPU pages `complete` passed, until `page` makes them textures.
    cpu: Vec<Vec<Page>>,
    /// Per layout entry, once `page` made it.
    pages: Vec<Option<Layers>>,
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
        let textures = s.frames.into_iter().chain(s.pages).flatten().flat_map(rids);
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

    /// `create` makes no texture.
    fn create_bytes(&self, _plan: &Plan) -> usize {
        0
    }

    /// Creates nothing: frames become textures as they arrive.
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        if plan.size[0] > MAX_TEXTURE_SIZE || plan.size[1] > MAX_TEXTURE_SIZE {
            return Err(UploadError::TooLarge);
        }
        let s = Set {
            size: plan.size,
            frames: vec![None; plan.frames],
            finished: None,
            cpu: Vec::new(),
            pages: Vec::new(),
            refused: false,
        };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        Ok(())
    }

    /// One `Image::create_from_data` + `texture_2d_create` per layer. The pixels go to `free_later`: once the page
    /// assembly let go of them this is their last reference, and freeing it here costs up to milliseconds.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return free_later(layers) };
        let started = Instant::now();
        let mut textures: Layers = [None; 4];
        let mut bytes = 0;
        let mut refused = false;
        for pixels in &layers {
            match texture(pixels.w, pixels.h, &pixels.bytes) {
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
            s.frames[index] = Some(textures);
        }
        self.charge(started, bytes);
    }

    /// Keeps the CPU pages, grouped by layout entry, for `page`; creates nothing.
    fn complete(&mut self, set: SetId, crop: Rect, pages: Option<Vec<Page>>) {
        let Some(s) = self.sets.get_mut(&set) else { return };
        let finished = Finished::new(s.frames.len(), crop, MAX_TEXTURE_SIZE, MAX_PAGE_BYTES);
        s.cpu = finished.pages.iter().map(|_| Vec::new()).collect();
        for page in pages.into_iter().flatten() {
            if let Some((entry, _)) = finished.locate(page.first_frame) {
                s.cpu[entry].push(page);
            }
        }
        s.pages = vec![None; finished.pages.len()];
        if finished.pages.is_empty() {
            // Nothing drawn: no page will replace the frames.
            let frames = std::mem::take(&mut s.frames);
            frames.into_iter().flatten().flat_map(rids).for_each(|rid| self.retired.retire(rid));
        }
        s.finished = Some(finished);
    }

    /// One `Image::create_from_data` + `texture_2d_create` per layer of layout entry `index`; the page's frames switch
    /// to it at once and their streaming textures are retired. The CPU pages go to `free_later`.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let Some(s) = self.sets.get_mut(&set) else { return Ok(()) };
        let Some(finished) = &s.finished else { return Ok(()) };
        let started = Instant::now();
        let layout = finished.pages[index];
        let cell = finished.cell();
        let mut textures: Layers = [None; 4];
        let mut bytes = 0;
        let mut refused = false;
        let pages = std::mem::take(&mut s.cpu[index]);
        for page in &pages {
            let pixels = page.bytes.as_deref().unwrap_or_default();
            match texture(page.cols * cell[0], page.rows * cell[1], pixels) {
                Some(rid) => textures[page.layer as usize] = Some(rid),
                None => refused = true,
            }
            bytes += pixels.len();
        }
        free_later(pages);
        if refused {
            rids(textures).for_each(|rid| self.retired.retire(rid));
            self.charge(started, bytes);
            return Err(UploadError::Device(format!("texture_2d_create refused page {index} of {set:?}")));
        }
        let frames = &mut s.frames[layout.first_frame..layout.first_frame + layout.frames];
        frames.iter_mut().filter_map(Option::take).flat_map(rids).for_each(|rid| self.retired.retire(rid));
        s.pages[index] = Some(textures);
        self.charge(started, bytes);
        Ok(())
    }

    /// The page cell once the frame's page exists; before that the frame's own texture (all of it before `complete`,
    /// its `crop` after).
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<(TextureRef, Rect)> {
        let s = self.sets.get(&set).filter(|s| !s.refused)?;
        let whole = Rect { x: 0, y: 0, w: s.size[0] as i32, h: s.size[1] as i32 };
        let rect = match &s.finished {
            Some(finished) => {
                let (page, rect) = finished.locate(index)?;
                if let Some(page) = &s.pages[page] {
                    return page[layer as usize].map(|rid| (TextureRef(rid.to_u64()), rect));
                }
                cropped(whole, finished.crop)
            }
            None => whole,
        };
        let rid = s.frames[index].as_ref()?[layer as usize]?;
        Some((TextureRef(rid.to_u64()), rect))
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
        let textures = sets.flat_map(|s| s.frames.into_iter().chain(s.pages).flatten().flat_map(rids));
        textures.chain(self.retired.drain()).for_each(|rid| server.free_rid(rid));
    }
}
