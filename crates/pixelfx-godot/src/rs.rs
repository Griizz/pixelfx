//! The RenderingServer upload route (Compatibility), on the main thread.
//!
//! While a set streams, each frame of each layer it draws on is a texture of its own (`Image::create_from_data` +
//! `texture_2d_create`), and, where the layer emits, an `R8` texture of its emission beside it, tied to the colour
//! texture by a `CanvasTexture` (see `emit`). The baker assembles the packed sheet's pages, the `R8` emission pages
//! included, on a worker and hands them to `complete`; `page` makes a page's texture. Once a colour page and its
//! emission page both exist, the cells on them switch to the pair and the frame textures of those cells are retired,
//! which free-after-rebind frees once no canvas item can still point at them. No empty sheet is created ahead: on
//! Compatibility that costs a GL texture per set at request time.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use godot::builtin::Rid;
use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{FlushReport, LayerPixels, PageFormat, Plan, Region, SetId, SheetLayout, TextureRef, UploadError, Uploader, free_later};

use crate::emit::{Godot, Server};
use crate::sheet::Retired;

/// The largest finished-sheet page one `page` call creates.
pub const MAX_PAGE_BYTES: usize = 1024 * 1024;

/// The largest texture side every Compatibility device takes: the `GL_MAX_TEXTURE_SIZE` minimum of OpenGL ES 3.0 and
/// WebGL 2. Godot reports no device limit without a RenderingDevice.
pub const MAX_TEXTURE_SIZE: u32 = 2048;

/// What a canvas item draws for one layer of one frame: its colour texture and, where it emits, the `R8` emission
/// texture and the `CanvasTexture` over both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drawn {
    colour: Rid,
    emit: Option<Emit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Emit {
    texture: Rid,
    canvas: Rid,
}

impl Drawn {
    /// What `region` hands out: the `CanvasTexture` where there is emission, else the colour texture itself.
    fn reference(self) -> TextureRef {
        TextureRef(self.emit.map_or(self.colour, |e| e.canvas).to_u64())
    }

    fn rids(self) -> impl Iterator<Item = Rid> {
        std::iter::once(self.colour).chain(self.emit.into_iter().flat_map(|e| [e.texture, e.canvas]))
    }
}

/// A frame's layers, indexed by `Layer as usize`.
type Layers = [Option<Drawn>; 4];

struct Set {
    /// Per frame once sent: its drawn box per layer (indexed by `Layer as usize`).
    boxes: Vec<Option<[Option<Rect>; 4]>>,
    /// Per frame: its streaming textures, each until the page of its cell exists.
    frames: Vec<Layers>,
    sheet: Option<Arc<SheetLayout>>,
    /// Per sheet page: the CPU pixels `complete` passed, until `page` makes them a texture.
    cpu: Vec<Option<Vec<u8>>>,
    /// Per sheet page (colour and emission), once `page` made it.
    pages: Vec<Option<Rid>>,
    /// Per colour page that has an emission page, the `CanvasTexture` over the pair once both exist.
    canvases: Vec<Option<Rid>>,
    /// Godot refused one of its frame textures: it draws nothing and makes no more textures.
    refused: bool,
}

/// The RenderingServer uploader. Main thread only.
#[derive(Default)]
pub struct RsUploader<S: Server = Godot> {
    server: S,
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
fn frame_region(texture: TextureRef, rect: Rect, emits: bool) -> Region {
    Region { texture, rect: Rect { x: 0, y: 0, ..rect }, at: [rect.x, rect.y], emits }
}

fn drawn_rids(layers: Layers) -> impl Iterator<Item = Rid> {
    layers.into_iter().flatten().flat_map(Drawn::rids)
}

impl RsUploader {
    pub fn new() -> RsUploader {
        RsUploader::default()
    }
}

impl<S: Server> RsUploader<S> {
    #[cfg(test)]
    fn with_server(server: S) -> RsUploader<S> {
        RsUploader { server, sets: HashMap::new(), retired: Retired::default(), work_ms: 0.0, bytes: 0, worked: false, failed: Vec::new() }
    }

    fn charge(&mut self, started: Instant, bytes: usize) {
        self.work_ms += started.elapsed().as_secs_f64() * 1e3;
        self.bytes += bytes;
        self.worked = true;
    }

    fn release(&mut self, s: Set) {
        free_later(s.cpu);
        let textures = s.frames.into_iter().flat_map(drawn_rids).chain(s.pages.into_iter().flatten()).chain(s.canvases.into_iter().flatten());
        textures.for_each(|rid| self.retired.retire(rid));
    }

    /// The reference of sheet page `page` (a colour page) for `region`: the page, or its `CanvasTexture` when it has an
    /// emission page; `None` until everything it needs exists.
    fn page_ref(s: &Set, sheet: &SheetLayout, page: usize) -> Option<TextureRef> {
        let colour = s.pages[page]?;
        match sheet.emit_page(page) {
            None => Some(TextureRef(colour.to_u64())),
            Some(emit) => {
                s.pages[emit]?;
                s.canvases[page].map(|ct| TextureRef(ct.to_u64()))
            }
        }
    }
}

impl<S: Server> Uploader for RsUploader<S> {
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
            canvases: Vec::new(),
            refused: false,
        };
        if let Some(old) = self.sets.insert(set, s) {
            self.release(old);
        }
        Ok(())
    }

    /// One `Image::create_from_data` + `texture_2d_create` per layer the frame draws on, of its drawn rect's size, and
    /// another `R8` one for the layer's emission where it has any, with the `CanvasTexture` over the pair. The pixels
    /// go to `free_later`: once the page assembly let go of them this is their last reference, and freeing it here
    /// costs up to milliseconds.
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        let Some(s) = self.sets.get_mut(&set).filter(|s| !s.refused) else { return free_later(layers) };
        let started = Instant::now();
        let mut drawn: Layers = [None; 4];
        let mut boxes = [None; 4];
        let mut bytes = 0;
        let mut refused = false;
        for pixels in &layers {
            let (w, h) = (pixels.rect.w as u32, pixels.rect.h as u32);
            boxes[pixels.layer as usize] = Some(pixels.rect);
            let colour = self.server.texture(w, h, PageFormat::Rgba8, &pixels.bytes);
            let emit = pixels.emit.as_ref().map(|e| self.server.texture(w, h, PageFormat::R8, e));
            match (colour, emit) {
                (Some(colour), None) => drawn[pixels.layer as usize] = Some(Drawn { colour, emit: None }),
                (Some(colour), Some(Some(texture))) => {
                    let canvas = self.server.canvas_texture(colour, texture);
                    drawn[pixels.layer as usize] = Some(Drawn { colour, emit: Some(Emit { texture, canvas }) });
                }
                (colour, emit) => {
                    refused = true;
                    colour.into_iter().chain(emit.flatten()).for_each(|rid| self.retired.retire(rid));
                }
            }
            bytes += pixels.staged_bytes();
        }
        free_later(layers);
        if refused {
            // A frame missing a layer would draw partly; the whole set is reported failed instead.
            s.refused = true;
            drawn_rids(drawn).for_each(|rid| self.retired.retire(rid));
            self.failed.push((set, UploadError::Device(format!("texture_2d_create refused frame {index} of {set:?}"))));
        } else {
            s.frames[index] = drawn;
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
        s.canvases = vec![None; sheet.pages.len()];
        s.sheet = Some(sheet);
    }

    /// One `Image::create_from_data` + `texture_2d_create` for sheet page `index`, colour (`RGBA8`) or emission (`R8`).
    /// Once a colour page and its emission page both exist, a `CanvasTexture` is made over them, the cells on them
    /// switch to it at once and their streaming textures are retired. The CPU page goes to `free_later`.
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let Some(s) = self.sets.get_mut(&set) else { return Ok(()) };
        let Some(sheet) = s.sheet.clone() else { return Ok(()) };
        let page = sheet.pages[index];
        let started = Instant::now();
        let pixels = s.cpu[index].take().unwrap_or_default();
        let bytes = pixels.len();
        let made = self.server.texture(page.size[0], page.size[1], page.format, &pixels);
        free_later(pixels);
        let Some(rid) = made else {
            self.charge(started, bytes);
            return Err(UploadError::Device(format!("texture_2d_create refused page {index} of {set:?}")));
        };
        s.pages[index] = Some(rid);
        let colour = sheet.colour_page(index).unwrap_or(index);
        let emit = sheet.emit_page(colour);
        if let (Some(colour_rid), pair) = (s.pages[colour], emit.map(|e| s.pages[e])) {
            match pair {
                None => {}
                Some(None) => {
                    self.charge(started, bytes);
                    return Ok(());
                }
                Some(Some(emit_rid)) => s.canvases[colour] = Some(self.server.canvas_texture(colour_rid, emit_rid)),
            }
            let layer = sheet.pages[colour].layer;
            for (frame, _) in sheet.cells_on(colour) {
                if let Some(old) = s.frames[frame][layer as usize].take() {
                    old.rids().for_each(|rid| self.retired.retire(rid));
                }
            }
        }
        self.charge(started, bytes);
        Ok(())
    }

    /// The sheet cell once its page (and emission page) exists; before that the frame's own texture, which holds just
    /// its drawn rect. Empty for a layer the frame draws nothing on.
    fn region(&self, set: SetId, index: usize, layer: Layer) -> Option<Region> {
        let s = self.sets.get(&set).filter(|s| !s.refused)?;
        if let Some(sheet) = &s.sheet {
            let Some(c) = sheet.cell(index, layer) else { return (index < sheet.frames()).then_some(Region::EMPTY) };
            if let Some(texture) = Self::page_ref(s, sheet, c.page) {
                let rect = Rect { x: c.at[0] as i32, y: c.at[1] as i32, w: c.rect.w, h: c.rect.h };
                return Some(Region { texture, rect, at: [c.rect.x, c.rect.y], emits: sheet.emit_page(c.page).is_some() });
            }
        }
        let Some(b) = s.boxes.get(index)?.as_ref()?[layer as usize] else { return Some(Region::EMPTY) };
        let drawn = s.frames[index][layer as usize]?;
        Some(frame_region(drawn.reference(), b, drawn.emit.is_some()))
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
            due.into_iter().for_each(|rid| self.server.free(rid));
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

impl<S: Server> Drop for RsUploader<S> {
    /// Frees every texture at once: the owner drops the uploader only once nothing draws its textures any more.
    fn drop(&mut self) {
        let sets: Vec<Set> = self.sets.drain().map(|(_, s)| s).collect();
        let textures = sets.into_iter().flat_map(|s| {
            s.frames.into_iter().flat_map(drawn_rids).chain(s.pages.into_iter().flatten()).chain(s.canvases.into_iter().flatten())
        });
        let all: Vec<Rid> = textures.chain(self.retired.drain()).collect();
        all.into_iter().for_each(|rid| self.server.free(rid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::fake::Fake;

    const SET: SetId = SetId(1);
    const BOX: Rect = Rect { x: 1, y: 1, w: 2, h: 2 };

    fn plan() -> Plan {
        Plan { size: [8, 8], origin: [4, 4], frames: 4, fps: 30.0, looping: false }
    }

    /// A layer drawn in `BOX`, with emission over all of it when `emit`.
    fn drawn(layer: Layer, emit: bool) -> LayerPixels {
        let n = BOX.w as usize * BOX.h as usize;
        LayerPixels { layer, rect: BOX, bytes: vec![255; n * 4].into(), emit: emit.then(|| vec![128; n].into()) }
    }

    fn uploader() -> RsUploader<Fake> {
        RsUploader::with_server(Fake::default())
    }

    #[test]
    fn a_frame_texture_holds_only_its_rect_and_the_region_puts_it_back_at_the_rects_offset() {
        let rect = Rect { x: 40, y: 25, w: 3, h: 2 };
        let region = frame_region(TextureRef(9), rect, false);
        assert_eq!(region, Region { texture: TextureRef(9), rect: Rect { x: 0, y: 0, w: 3, h: 2 }, at: [40, 25], emits: false });
        assert!(!region.is_empty());
    }

    #[test]
    fn an_emitting_layer_is_an_r8_texture_beside_its_colour_texture_under_one_canvas_texture_and_its_bytes_are_counted() {
        let mut u = uploader();
        u.create(SET, &plan()).unwrap();
        u.frame(SET, 0, vec![drawn(Layer::Base, true), drawn(Layer::Front, false)]);
        assert_eq!((u.server.live(PageFormat::Rgba8), u.server.live(PageFormat::R8)), (2, 1), "Front has no emission, so no R8");
        assert_eq!(u.server.bytes(PageFormat::R8), 2 * 2, "a byte a pixel");
        assert_eq!(u.flush().bytes, 2 * 2 * 4 + 2 * 2 + 2 * 2 * 4, "the upload counts both colour layers and the emission");

        let [(&ct, &(colour, specular))] = u.server.canvases.iter().collect::<Vec<_>>()[..] else { panic!("one canvas texture") };
        assert_eq!(u.server.textures[&colour.to_u64()].format, PageFormat::Rgba8);
        assert_eq!(u.server.textures[&specular.to_u64()].format, PageFormat::R8, "emission is the specular channel");
        let base = u.region(SET, 0, Layer::Base).unwrap();
        assert_eq!((base.texture, base.rect, base.at), (TextureRef(ct), Rect { x: 0, y: 0, w: 2, h: 2 }, [1, 1]));
        assert!(base.emits);
        let front = u.region(SET, 0, Layer::Front).unwrap().texture;
        assert!(!u.region(SET, 0, Layer::Front).unwrap().emits);
        assert!(u.server.textures.contains_key(&front.0), "a layer without emission draws its plain texture");
    }

    #[test]
    fn a_look_without_emission_makes_no_r8_texture_and_no_canvas_texture() {
        let mut u = uploader();
        u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        for i in 0..4 {
            u.frame(SET, i, vec![drawn(Layer::Base, false)]);
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            boxes.push(b);
        }
        let sheet = SheetLayout::pack(&boxes, 2048, MAX_PAGE_BYTES).unwrap().with_emission(&[[false; 4]; 4]);
        u.complete(SET, Arc::new(sheet), Some(vec![vec![255; 8 * 2 * 4]]));
        u.page(SET, 0).unwrap();
        for _ in 0..3 {
            u.flush();
        }
        assert_eq!((u.server.live(PageFormat::R8), u.server.canvases.len()), (0, 0));
        assert_eq!(u.server.live(PageFormat::Rgba8), 1, "the frame textures went when the page replaced them");
    }

    #[test]
    fn the_cells_switch_to_the_pages_once_the_colour_page_and_its_r8_page_both_exist() {
        let mut u = uploader();
        u.create(SET, &plan()).unwrap();
        let mut boxes = Vec::new();
        let mut emits = Vec::new();
        for i in 0..4 {
            let emit = i >= 2;
            u.frame(SET, i, vec![drawn(Layer::Base, emit)]);
            let mut b = [None; 4];
            b[Layer::Base as usize] = Some(BOX);
            boxes.push(b);
            emits.push([false, emit, false, false]);
        }
        let sheet = Arc::new(SheetLayout::pack(&boxes, 2048, MAX_PAGE_BYTES).unwrap().with_emission(&emits));
        assert_eq!(sheet.pages.iter().map(|p| p.format).collect::<Vec<_>>(), [PageFormat::Rgba8, PageFormat::R8]);
        u.complete(SET, Arc::clone(&sheet), Some(vec![vec![255; 8 * 2 * 4], vec![0; 8 * 2]]));
        u.flush();
        let frames = u.server.textures.len();

        u.page(SET, 0).unwrap();
        let streaming = u.region(SET, 2, Layer::Base).unwrap();
        assert_eq!(streaming.rect.x, 0, "still its own texture: the R8 page is not there yet");
        for _ in 0..3 {
            u.flush();
        }
        assert_eq!(u.server.textures.len(), frames + 1, "nothing was freed for a half-made pair");

        u.page(SET, 1).unwrap();
        let g = u.region(SET, 2, Layer::Base).unwrap();
        assert_eq!(g.rect, Rect { x: 4, y: 0, w: 2, h: 2 }, "the sheet cell");
        let (colour, specular) = u.server.canvases[&g.texture.0];
        assert_eq!((u.server.textures[&colour.to_u64()].size, u.server.textures[&specular.to_u64()].format), ([8, 2], PageFormat::R8));
        assert_eq!(u.region(SET, 0, Layer::Base).map(|g| g.texture), Some(g.texture), "frames without emission share the pair");

        for _ in 0..3 {
            u.flush();
        }
        assert_eq!((u.server.live(PageFormat::Rgba8), u.server.live(PageFormat::R8), u.server.canvases.len()), (1, 1, 1), "just the pair");
        assert_eq!(u.server.bytes(PageFormat::R8), 8 * 2);
    }

    #[test]
    fn freeing_a_set_frees_its_r8_textures_and_canvas_textures_once() {
        let mut u = uploader();
        u.create(SET, &plan()).unwrap();
        u.frame(SET, 0, vec![drawn(Layer::Base, true)]);
        u.free(SET);
        for _ in 0..3 {
            u.flush();
        }
        assert!(u.server.textures.is_empty() && u.server.canvases.is_empty());

    }

    #[test]
    fn dropping_the_uploader_frees_what_is_still_live() {
        let shared = Shared::default();
        let mut u = RsUploader::with_server(shared.clone());
        u.create(SET, &plan()).unwrap();
        u.frame(SET, 0, vec![drawn(Layer::Base, true)]);
        u.free(SET);
        u.create(SET, &plan()).unwrap();
        u.frame(SET, 0, vec![drawn(Layer::Base, true)]);
        assert_eq!(shared.0.borrow().textures.len(), 4);
        drop(u);
        let fake = shared.0.borrow();
        assert!(fake.textures.is_empty() && fake.canvases.is_empty());
    }

    #[test]
    fn a_refused_r8_texture_fails_the_frame_and_leaks_nothing() {
        let mut u = RsUploader::with_server(RefuseNth(Fake::default(), 2));
        u.create(SET, &plan()).unwrap();
        u.frame(SET, 0, vec![drawn(Layer::Base, true)]);
        assert_eq!(u.take_failed().len(), 1);
        assert_eq!(u.region(SET, 0, Layer::Base), None);
        for _ in 0..3 {
            u.flush();
        }
        assert!(u.server.0.textures.is_empty(), "the colour texture made before the refusal is freed");
    }

    /// A [`Fake`] a test can look into after the uploader owns it.
    #[derive(Clone, Default)]
    struct Shared(std::rc::Rc<std::cell::RefCell<Fake>>);

    impl Server for Shared {
        fn texture(&mut self, w: u32, h: u32, format: PageFormat, bytes: &[u8]) -> Option<Rid> {
            self.0.borrow_mut().texture(w, h, format, bytes)
        }

        fn canvas_texture(&mut self, colour: Rid, emit: Rid) -> Rid {
            self.0.borrow_mut().canvas_texture(colour, emit)
        }

        fn free(&mut self, rid: Rid) {
            self.0.borrow_mut().free(rid);
        }
    }

    /// A [`Fake`] that refuses its `n`th texture.
    struct RefuseNth(Fake, usize);

    impl Server for RefuseNth {
        fn texture(&mut self, w: u32, h: u32, format: PageFormat, bytes: &[u8]) -> Option<Rid> {
            self.1 -= 1;
            self.0.refuse = self.1 == 0;
            self.0.texture(w, h, format, bytes)
        }

        fn canvas_texture(&mut self, colour: Rid, emit: Rid) -> Rid {
            self.0.canvas_texture(colour, emit)
        }

        fn free(&mut self, rid: Rid) {
            self.0.free(rid);
        }
    }
}
