use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use pixelfx::core::bake::Bake;
use pixelfx::core::fx::{Effect, Meta, Opts, Sim};
use pixelfx::core::js::json_parse;
use pixelfx::core::math::Rect;
use pixelfx::core::render::RenderOpts;
use pixelfx::core::{Layer, Painter};
use pixelfx_baker::{
    BakeError, Baker, BakerConfig, BudgetConfig, CacheKey, EffectLook, FlushReport, LayerPixels, Plan, Region, Route,
    PageFormat, SetId, SheetLayout, State, TextureRef, TickReport, UploadError, Uploader,
};

const MIB: f64 = 1024.0 * 1024.0;
const RED: u32 = 0xff00_00ff;
const MAX_TEXTURE: u32 = 4096;

#[derive(Clone, Debug, PartialEq)]
enum Op {
    Create(SetId),
    Frame(SetId, usize),
    Complete(SetId),
    Page(SetId, usize),
    Free(SetId),
}

/// What `complete` handed over.
struct Sheet {
    layout: Arc<SheetLayout>,
    pages: Option<Vec<Vec<u8>>>,
}

/// Records every call. A flush reports `ms_per_mib` for the bytes sent since the last one: every byte charged, or with
/// `uploaded_only` the frame bytes alone (pages are GPU work, as on the RenderingDevice route).
struct Fake {
    cpu_atlas: bool,
    ms_per_mib: f64,
    uploaded_only: bool,
    ops: Vec<Op>,
    frames: HashMap<(SetId, usize), Vec<LayerPixels>>,
    plans: HashMap<SetId, Plan>,
    sheets: HashMap<SetId, Sheet>,
    pages: HashMap<SetId, usize>,
    /// Sets whose canvas exists: created, and neither freed nor paged in full.
    canvases: HashSet<SetId>,
    most_canvases: usize,
    batch: usize,
    /// Sets `take_failed` reports next, as a render thread would.
    refuse: Arc<Mutex<Vec<(SetId, UploadError)>>>,
}

impl Fake {
    fn rd() -> Fake {
        Fake {
            cpu_atlas: false,
            ms_per_mib: 0.2,
            uploaded_only: false,
            ops: Vec::new(),
            frames: HashMap::new(),
            plans: HashMap::new(),
            sheets: HashMap::new(),
            pages: HashMap::new(),
            canvases: HashSet::new(),
            most_canvases: 0,
            batch: 0,
            refuse: Arc::default(),
        }
    }

    fn rs() -> Fake {
        Fake { cpu_atlas: true, ..Fake::rd() }
    }

    fn count(&self, f: impl Fn(&Op) -> bool) -> usize {
        self.ops.iter().filter(|o| f(o)).count()
    }
}

impl Uploader for Fake {
    fn needs_cpu_atlas(&self) -> bool {
        self.cpu_atlas
    }
    fn max_texture_size(&self) -> u32 {
        MAX_TEXTURE
    }
    fn max_page_bytes(&self) -> usize {
        8 << 20
    }
    fn create(&mut self, set: SetId, plan: &Plan) -> Result<(), UploadError> {
        self.plans.insert(set, plan.clone());
        self.canvases.insert(set);
        self.most_canvases = self.most_canvases.max(self.canvases.len());
        self.ops.push(Op::Create(set));
        Ok(())
    }
    fn frame(&mut self, set: SetId, index: usize, layers: Vec<LayerPixels>) {
        self.batch += layers.iter().map(LayerPixels::staged_bytes).sum::<usize>();
        self.frames.insert((set, index), layers);
        self.ops.push(Op::Frame(set, index));
    }
    fn complete(&mut self, set: SetId, sheet: Arc<SheetLayout>, pages: Option<Vec<Vec<u8>>>) {
        self.sheets.insert(set, Sheet { layout: sheet, pages });
        self.ops.push(Op::Complete(set));
    }
    fn page(&mut self, set: SetId, index: usize) -> Result<(), UploadError> {
        let layout = &self.sheets[&set].layout;
        if !self.uploaded_only {
            self.batch += layout.pages[index].bytes();
        }
        let done = self.pages.entry(set).or_default();
        *done += 1;
        if *done == layout.pages.len() {
            self.canvases.remove(&set);
        }
        self.ops.push(Op::Page(set, index));
        Ok(())
    }
    fn region(&self, set: SetId, index: usize, _layer: Layer) -> Option<Region> {
        self.frames.contains_key(&(set, index)).then_some(Region { texture: TextureRef(set.0), ..Region::EMPTY })
    }
    fn free(&mut self, set: SetId) {
        self.canvases.remove(&set);
        self.ops.push(Op::Free(set));
    }
    fn flush(&mut self) -> FlushReport {
        let bytes = std::mem::take(&mut self.batch);
        FlushReport { batch_ms: Some(self.ms_per_mib * bytes as f64 / MIB), bytes }
    }
    fn take_failed(&mut self) -> Vec<(SetId, UploadError)> {
        std::mem::take(&mut *self.refuse.lock().unwrap())
    }
}

fn dot(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.px(o.num("n"), 0.0, RED);
    p.light(0.0, 0.0, 0xffff_ffff, 1.0);
}

/// Base and Light, four frames, the pivot in the middle.
const DOT_META: Meta = Meta {
    name: "test-dot",
    canvas: pixelfx::fixed!(size: [8.0, 8.0], origin: [4.0, 4.0]),
    duration: 0.1,
    options: r#"{ "n": 0 }"#,
    ..Meta::DEFAULT
};
static DOT: Effect = Effect { meta: DOT_META, draw: Some(dot), ..Effect::EMPTY };
/// Base pixels at 0 (glowing) and 2 (not) from `n`, and the light at the pivot: a 3 x 1 Base box whose first pixel emits.
fn glow(p: &mut Painter<'_>, _t: f64, o: &Opts) {
    p.glowing(1.0, |p| p.px(o.num("n"), 0.0, RED));
    p.px(o.num("n") + 2.0, 0.0, RED);
    p.light(0.0, 0.0, 0xffff_ffff, 1.0);
}

static GLOW: Effect = Effect { meta: Meta { name: "test-glow", ..DOT_META }, draw: Some(glow), ..Effect::EMPTY };

/// A 3 x 3 Base block at (4, 4) whose pixels emit at a strength of their own.
fn tiers(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
    for i in 0..9 {
        p.glowing(0.1 * (i + 1) as f64, |p| p.px((i % 3) as f64, (i / 3) as f64, RED));
    }
}

static TIERS: Effect = Effect { meta: Meta { name: "test-tiers", ..DOT_META }, draw: Some(tiers), ..Effect::EMPTY };

/// Fills the square of side `2 * half` round the origin on Base and lights its two opposite corners, so the rects of
/// both layers span the whole square: a frame of `2 * half` squared pixels twice over.
fn slab(p: &mut Painter<'_>, half: f64) {
    p.rect(-half, -half, 2.0 * half, 2.0 * half, RED, 1.0);
    p.light(-half, -half, 0xffff_ffff, 1.0);
    p.light(half - 1.0, half - 1.0, 0xffff_ffff, 1.0);
}

fn big(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
    slab(p, 32.0);
}

fn huge(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
    slab(p, 128.0);
}

/// 32 KiB sheet frames.
static BIG: Effect =
    Effect { meta: Meta { name: "test-big", canvas: pixelfx::fixed!(size: [64.0, 64.0], origin: [32.0, 32.0]), ..DOT_META }, draw: Some(big), ..Effect::EMPTY };
/// 512 KiB sheet frames.
static HUGE: Effect = Effect {
    meta: Meta { name: "test-huge", canvas: pixelfx::fixed!(size: [256.0, 256.0], origin: [128.0, 128.0]), ..DOT_META },
    draw: Some(huge),
    ..Effect::EMPTY
};
/// A 256 x 256 canvas (512 KiB with Base and Light) holding one pixel on each of them.
static SPECK: Effect = Effect {
    meta: Meta { name: "test-speck", canvas: pixelfx::fixed!(size: [256.0, 256.0], origin: [128.0, 128.0]), ..DOT_META },
    draw: Some(dot),
    ..Effect::EMPTY
};
static TOO_LARGE: Effect = Effect {
    meta: Meta { name: "test-too-large", canvas: pixelfx::fixed!(size: [MAX_TEXTURE as f64 + 1.0, 8.0], origin: [0.0, 0.0]), ..DOT_META },
    draw: Some(dot),
    ..Effect::EMPTY
};

struct Still;

impl Sim for Still {
    fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        p.px(0.0, 0.0, RED);
    }
}

fn still(_: &Opts) -> Box<dyn Sim> {
    Box::new(Still)
}

static SIM: Effect = Effect { meta: Meta { name: "test-sim", ..DOT_META }, create: Some(still), ..Effect::EMPTY };

fn panics(p: &mut Painter<'_>, t: f64, _o: &Opts) {
    assert!(t < 0.05, "frame 2 breaks");
    p.px(0.0, 0.0, RED);
}

static PANICS: Effect = Effect { meta: Meta { name: "test-panics", ..DOT_META }, draw: Some(panics), ..Effect::EMPTY };

/// Base in every frame, Front from the second frame on.
fn late_front(p: &mut Painter<'_>, t: f64, _o: &Opts) {
    p.px(0.0, 0.0, RED);
    if t > 0.0 {
        p.on(Layer::Front);
        p.px(1.0, 0.0, RED);
    }
}

static LATE_FRONT: Effect = Effect { meta: Meta { name: "test-late-front", ..DOT_META }, draw: Some(late_front), ..Effect::EMPTY };

static COUNTED_DRAWS: AtomicUsize = AtomicUsize::new(0);

fn counted(p: &mut Painter<'_>, t: f64, o: &Opts) {
    COUNTED_DRAWS.fetch_add(1, Ordering::SeqCst);
    dot(p, t, o);
}

static COUNTED: Effect = Effect { meta: Meta { name: "test-counted", ..DOT_META }, draw: Some(counted), ..Effect::EMPTY };

static SLOW_STARTED: AtomicBool = AtomicBool::new(false);
static SLOW_FRAMES: AtomicUsize = AtomicUsize::new(0);
static SLOW_THREAD: Mutex<Option<String>> = Mutex::new(None);

struct Slow;

impl Sim for Slow {
    fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        *SLOW_THREAD.lock().unwrap() = thread::current().name().map(str::to_string);
        SLOW_STARTED.store(true, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(100));
        SLOW_FRAMES.fetch_add(1, Ordering::SeqCst);
        p.px(0.0, 0.0, RED);
    }
}

fn slow(_: &Opts) -> Box<dyn Sim> {
    Box::new(Slow)
}

/// Ten seconds of 100 ms frames.
static SLOW: Effect =
    Effect { meta: Meta { name: "test-slow", duration: 10.0, ..DOT_META }, create: Some(slow), ..Effect::EMPTY };

static SPLIT_THREADS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn split(p: &mut Painter<'_>, t: f64, o: &Opts) {
    SPLIT_THREADS.lock().unwrap().extend(thread::current().name().map(str::to_string));
    thread::sleep(Duration::from_millis(20));
    dot(p, t, o);
}

/// Draw-only, 16 frames of 20 ms.
static SPLIT: Effect =
    Effect { meta: Meta { name: "test-split", duration: 0.5, ..DOT_META }, draw: Some(split), ..Effect::EMPTY };

fn config(workers: usize) -> BakerConfig {
    BakerConfig { workers: Some(workers), ..BakerConfig::default() }
}

fn look(fx: &'static Effect, json: &str) -> EffectLook {
    EffectLook::new(fx, &Opts::from_json(json_parse(json).unwrap()), None)
}

/// Requests and pins, as an attachment does.
fn attach(b: &mut Baker<Fake>, fx: &'static Effect, json: &str, variant: u8) -> CacheKey {
    let key = b.request(fx, look(fx, json), variant);
    b.pin(&key);
    key
}

fn set(b: &Baker<Fake>, key: &CacheKey) -> SetId {
    b.entry(key).unwrap().set
}

fn resident(b: &Baker<Fake>, key: &CacheKey) -> bool {
    b.entry(key).is_some_and(|e| e.state == State::Resident)
}

/// Step mode: paints and ticks until nothing is left to do.
fn run_steps(b: &mut Baker<Fake>) -> Vec<TickReport> {
    let mut reports = Vec::new();
    for _ in 0..10_000 {
        let mut stepped = false;
        while b.step() {
            stepped = true;
        }
        let r = b.tick();
        let idle = !stepped && r.admitted_ops == 0 && b.stats().open_bakes == 0 && b.stats().queue_depth == 0;
        reports.push(r);
        if idle {
            return reports;
        }
    }
    panic!("step mode did not settle");
}

/// Worker threads: ticks until `done`.
fn tick_until(b: &mut Baker<Fake>, mut done: impl FnMut(&Baker<Fake>) -> bool) -> Vec<TickReport> {
    let start = Instant::now();
    let mut reports = Vec::new();
    loop {
        reports.push(b.tick());
        if done(b) {
            return reports;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "timed out");
        thread::sleep(Duration::from_millis(1));
    }
}

fn warnings<'a>(reports: &'a [TickReport], needle: &'a str) -> impl Iterator<Item = &'a String> {
    reports.iter().flat_map(|r| &r.warnings).filter(move |w| w.contains(needle))
}

fn painted_frames(b: &Baker<Fake>) -> Vec<(SetId, usize)> {
    b.uploader()
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Frame(s, i) => Some((*s, *i)),
            _ => None,
        })
        .collect()
}

#[test]
fn step_paints_exactly_one_frame() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &COUNTED, "{}", 0);
    assert!(b.step());
    assert_eq!(COUNTED_DRAWS.load(Ordering::SeqCst), 1);
    b.tick();
    assert_eq!(painted_frames(&b), [(set(&b, &k), 0)]);
    assert!(b.frame_ready(&k, 0));
    assert!(!b.frame_ready(&k, 1));
}

#[test]
fn a_playing_bake_paints_first_and_a_sim_bake_yields_to_it() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let sim = attach(&mut b, &SIM, "{}", 0);
    let mut order = Vec::new();
    let mut step = |b: &mut Baker<Fake>| {
        assert!(b.step());
        b.tick();
        let frames = painted_frames(b);
        order.push(*frames.last().unwrap());
    };
    step(&mut b);
    let dot = attach(&mut b, &DOT, "{}", 0);
    b.mark_playing(&dot);
    for _ in 0..5 {
        step(&mut b);
    }
    let (s, d) = (set(&b, &sim), set(&b, &dot));
    assert_eq!(order, [(s, 0), (d, 0), (d, 1), (d, 2), (d, 3), (s, 1)]);
}

#[test]
fn a_playing_bake_opens_within_one_step_while_other_bakes_fill_the_slots() {
    let mut b = Baker::new(BakerConfig { max_open_bakes: Some(2), ..config(0) }, Fake::rd(), Route::Rd);
    let shown: Vec<CacheKey> = (0..3).map(|v| attach(&mut b, &SIM, "{}", v)).collect();
    let dot = attach(&mut b, &DOT, "{}", 0);
    b.mark_playing(&dot);
    assert!(b.step());
    b.tick();
    let d = set(&b, &dot);
    assert!(b.uploader().ops.contains(&Op::Create(d)));
    assert_eq!(painted_frames(&b).last(), Some(&(d, 0)));
    assert!(b.stats().open_bakes <= 2);
    run_steps(&mut b);
    assert!(resident(&b, &dot) && shown.iter().all(|k| resident(&b, k)));
    assert!(b.uploader().most_canvases <= 2, "{} canvases", b.uploader().most_canvases);
}

#[test]
fn a_panicking_effect_is_tombstoned_and_never_retried() {
    let mut b = Baker::new(config(2), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &PANICS, "{}", 0);
    let s = set(&b, &k);
    let reports = tick_until(&mut b, |b| matches!(b.entry(&k).map(|e| &e.state), Some(State::Failed(_))));
    assert!(matches!(&b.entry(&k).unwrap().state, State::Failed(BakeError::Panicked(m)) if m.contains("frame 2 breaks")));
    assert_eq!(warnings(&reports, "test-panics").count(), 1);
    assert!(b.uploader().ops.contains(&Op::Free(s)));
    assert_eq!((b.stats().failed, b.stats().open_bakes), (1, 0));
    // the same look is a hit on its tombstone: nothing new is created
    b.request(&PANICS, look(&PANICS, "{}"), 0);
    b.tick();
    assert_eq!(b.uploader().count(|o| matches!(o, Op::Create(_))), 1);
    assert_eq!(b.stats().hits, 1);
}

#[test]
fn a_layer_only_some_frames_draw_on_is_in_the_sheet_for_those_frames() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &LATE_FRONT, "{}", 0);
    run_steps(&mut b);
    assert!(resident(&b, &k));
    let sheet = b.sheet(&k).unwrap();
    assert_eq!(sheet.pages.iter().map(|p| p.layer).collect::<Vec<_>>(), [Layer::Base, Layer::Front]);
    assert!(sheet.cell(0, Layer::Front).is_none());
    assert!((1..4).all(|f| sheet.cell(f, Layer::Front).is_some()));
    assert!((0..4).all(|f| sheet.cell(f, Layer::Base).is_some() && sheet.cell(f, Layer::Back).is_none()));
    let s = set(&b, &k);
    let frames = &b.uploader().frames;
    assert_eq!(frames[&(s, 0)].iter().map(|l| l.layer).collect::<Vec<_>>(), [Layer::Base]);
    assert_eq!(frames[&(s, 1)].iter().map(|l| l.layer).collect::<Vec<_>>(), [Layer::Base, Layer::Front]);
}

/// Small drawings that move on all four layers of a 256 x 256 canvas: Base two pixels walking right (a 3 x 4 box),
/// Front one pixel from the second frame on, Back one pixel in the even frames, the Light one pixel at the origin.
fn rover(p: &mut Painter<'_>, t: f64, _o: &Opts) {
    let i = (t * 30.0).round();
    p.px(i, -20.0, RED);
    p.px(i + 2.0, -17.0, 0xff00_ff00);
    if i >= 1.0 {
        p.on(Layer::Front);
        p.px(-100.0, 90.0, 0xff00_ff00);
    }
    if i % 2.0 == 0.0 {
        p.on(Layer::Back);
        p.px(60.0, -100.0, RED);
    }
    p.light(0.0, 0.0, 0xffff_ffff, 1.0);
}

static ROVER: Effect = Effect {
    meta: Meta { name: "test-rover", canvas: pixelfx::fixed!(size: [256.0, 256.0], origin: [128.0, 128.0]), ..DOT_META },
    draw: Some(rover),
    ..Effect::EMPTY
};

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

/// What the baker handed over for each frame of a finished `ROVER` bake.
fn rover_frames(b: &Baker<Fake>, k: &CacheKey) -> Vec<Vec<LayerPixels>> {
    let s = set(b, k);
    (0..4).map(|i| b.uploader().frames[&(s, i)].clone()).collect()
}

#[test]
fn a_frames_layers_carry_only_their_drawn_rects() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &ROVER, "{}", 0);
    run_steps(&mut b);
    let mut sent = 0;
    for (i, layers) in rover_frames(&b, &k).iter().enumerate() {
        let i = i as i32;
        let mut want = Vec::new();
        if i % 2 == 0 {
            want.push((Layer::Back, rect(188, 28, 1, 1)));
        }
        want.push((Layer::Base, rect(128 + i, 108, 3, 4)));
        if i >= 1 {
            want.push((Layer::Front, rect(28, 218, 1, 1)));
        }
        want.push((Layer::Light, rect(128, 128, 1, 1)));
        assert_eq!(layers.iter().map(|l| (l.layer, l.rect)).collect::<Vec<_>>(), want, "frame {i}");
        for l in layers {
            assert_eq!(l.bytes.len(), l.rect.w as usize * l.rect.h as usize * 4, "frame {i} {}", l.layer.name());
            sent += l.bytes.len();
        }
    }
    // pixels: Back twice, Front three times, Light four times, Base four boxes of 3 x 4 (a canvas frame is 256 KiB a layer)
    assert_eq!(sent, (2 + 3 + 4 + 4 * 12) * 4);
}

/// The layers of a frame put back at their offsets into canvas-sized RGBA buffers, indexed by `Layer as usize`.
fn rebuilt(layers: &[LayerPixels]) -> Vec<Vec<u8>> {
    let mut out = vec![vec![0u8; 256 * 256 * 4]; 4];
    for l in layers {
        let w = l.rect.w as usize * 4;
        for row in 0..l.rect.h as usize {
            let at = ((l.rect.y as usize + row) * 256 + l.rect.x as usize) * 4;
            out[l.layer as usize][at..at + w].copy_from_slice(&l.bytes[row * w..(row + 1) * w]);
        }
    }
    out
}

/// Opaque pixels of Back, Base, Front in draw order, each over the one below, the Light's lit pixels over them all.
fn stacked(layers: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0u8; 256 * 256 * 4];
    for l in [Layer::Back, Layer::Base, Layer::Front, Layer::Light] {
        for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(layers[l as usize].as_chunks::<4>().0) {
            if p[3] != 0 {
                o.copy_from_slice(p);
            }
        }
    }
    out
}

#[test]
fn the_rects_at_their_offsets_rebuild_the_whole_canvas_frames() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &ROVER, "{}", 0);
    run_steps(&mut b);
    let mut whole = Bake::new(&ROVER, &RenderOpts::default());
    for (i, layers) in rover_frames(&b, &k).iter().enumerate() {
        assert!(whole.step());
        let mut full = vec![vec![0u8; 256 * 256 * 4]; 4];
        for (l, px) in whole.rgba() {
            full[l as usize] = px;
        }
        let got = rebuilt(layers);
        for l in Layer::ALL {
            assert!(got[l as usize] == full[l as usize], "frame {i} {}", l.name());
        }
        assert!(stacked(&got) == stacked(&full), "frame {i} flat");
    }
}

fn pair(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
    p.px(0.0, 0.0, RED);
    p.px(5.0, 0.0, RED);
}

/// Two Base pixels five apart: a 6 x 1 rect.
static PAIR: Effect = Effect {
    meta: Meta { name: "test-pair", canvas: pixelfx::fixed!(size: [16.0, 8.0], origin: [4.0, 4.0]), ..DOT_META },
    draw: Some(pair),
    ..Effect::EMPTY
};

#[test]
fn post_paint_gets_the_rect_and_what_it_clears_shrinks_the_rect_or_drops_the_layer() {
    let hook = |clear: usize| {
        Arc::new(move |_l: Layer, px: &mut [u8], w: u32, h: u32| {
            assert_eq!((w, h, px.len()), (6, 1, 24), "the hook sees the rect, not the canvas");
            px[..clear].fill(0);
        })
    };
    // the leftmost pixel goes: the rect is cut again to the one that is left
    let mut b = Baker::new(BakerConfig { post_paint: Some(hook(4)), ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &PAIR, "{}", 0);
    run_steps(&mut b);
    let layers = &b.uploader().frames[&(set(&b, &k), 0)];
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].rect, rect(9, 4, 1, 1));
    assert_eq!(&*layers[0].bytes, &[255, 0, 0, 255]);
    // everything goes: the layer is not in the frame, and the sheet has no cell for it
    let mut b = Baker::new(BakerConfig { post_paint: Some(hook(24)), ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &PAIR, "{}", 0);
    run_steps(&mut b);
    assert!(resident(&b, &k));
    assert!(b.uploader().frames[&(set(&b, &k), 0)].is_empty());
    assert!(b.sheet(&k).unwrap().pages.is_empty());
}

/// Base: a 3 x 3 block of pixels, all different, in the first frame; a 2 x 2 block in the others. The colour of pixel
/// (x, y) of frame i is `mosaic_rgba`.
fn mosaic(p: &mut Painter<'_>, t: f64, _o: &Opts) {
    let i = (t * 30.0).round() as u32;
    let n = if i == 0 { 3 } else { 2 };
    for y in 0..n {
        for x in 0..n {
            let [r, g, b, a] = mosaic_rgba(i, x, y);
            p.px(x as f64, y as f64, u32::from_le_bytes([r, g, b, a]));
        }
    }
}

fn mosaic_rgba(i: u32, x: u32, y: u32) -> [u8; 4] {
    [(80 + 40 * x) as u8, (50 + 60 * y) as u8, (40 + 30 * i) as u8, 255]
}

/// The rows of `mosaic` frame `i` from column `x0` and row `y0` on, `n` pixels square.
fn mosaic_bytes(i: u32, x0: u32, y0: u32, n: u32) -> Vec<u8> {
    (y0..y0 + n).flat_map(|y| (x0..x0 + n).flat_map(move |x| mosaic_rgba(i, x, y))).collect()
}

static MOSAIC: Effect = Effect {
    meta: Meta { name: "test-mosaic", canvas: pixelfx::fixed!(size: [16.0, 8.0], origin: [4.0, 4.0]), ..DOT_META },
    draw: Some(mosaic),
    ..Effect::EMPTY
};

#[test]
fn the_hook_on_a_rect_of_several_rows_gets_its_rows_and_the_recut_keeps_each_row() {
    // Clears the first column and the first row of the rect it gets.
    let hook = Arc::new(|_l: Layer, px: &mut [u8], w: u32, h: u32| {
        assert!((w, h) == (3, 3) || (w, h) == (2, 2), "the rect of a 3 x 3 or a 2 x 2 block: {w} x {h}");
        for y in 0..h as usize {
            for x in 0..w as usize {
                if x == 0 || y == 0 {
                    px[(y * w as usize + x) * 4..][..4].fill(0);
                }
            }
        }
    });
    let mut b = Baker::new(BakerConfig { post_paint: Some(hook), ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &MOSAIC, "{}", 0);
    run_steps(&mut b);
    let s = set(&b, &k);
    let frames = &b.uploader().frames;
    let (cut, left) = (&frames[&(s, 0)][0], &frames[&(s, 1)][0]);
    assert_eq!(cut.rect, rect(5, 5, 2, 2), "the block at (4, 4) less its first row and column");
    assert_eq!(*cut.bytes, *mosaic_bytes(0, 1, 1, 2), "each row of what is left, not the first row twice");
    assert_eq!(left.rect, rect(5, 5, 1, 1));
    assert_eq!(*left.bytes, mosaic_rgba(1, 1, 1));
}

#[test]
fn the_cpu_pages_hold_every_row_of_every_cell_and_nothing_between_them() {
    let mut b = Baker::new(config(0), Fake::rs(), Route::Rs);
    let k = attach(&mut b, &MOSAIC, "{}", 0);
    run_steps(&mut b);
    let s = set(&b, &k);
    let sheet = &b.uploader().sheets[&s];
    let page = &sheet.layout.pages[0];
    assert_eq!(sheet.layout.pages.len(), 1);
    let (pw, ph) = (page.size[0] as usize, page.size[1] as usize);
    let mut want = vec![0u8; pw * ph * 4];
    let mut covered = 0;
    for f in 0..4u32 {
        let cell = sheet.layout.cell(f as usize, Layer::Base).unwrap();
        let n = if f == 0 { 3 } else { 2 };
        assert_eq!((cell.rect.w, cell.rect.h), (n, n));
        let bytes = mosaic_bytes(f, 0, 0, n as u32);
        assert_eq!(*b.uploader().frames[&(s, f as usize)][0].bytes, *bytes, "frame {f} as painted");
        for row in 0..n as usize {
            let at = ((cell.at[1] as usize + row) * pw + cell.at[0] as usize) * 4;
            want[at..at + n as usize * 4].copy_from_slice(&bytes[row * n as usize * 4..][..n as usize * 4]);
        }
        covered += (n * n) as usize;
    }
    assert!(covered < pw * ph, "a 3 x 3 cell next to 2 x 2 cells leaves gaps ({covered} of {})", pw * ph);
    assert!(sheet.pages.as_ref().unwrap()[0] == want, "page bytes: rows of each cell at its place, zero in the gaps");
}

/// A lamp at the pivot of a 16 x 8 canvas and lit but black pixels beyond it on all four sides: the Light's painter
/// box is 9 x 6, its shown pixels 1 x 1.
fn lamp(p: &mut Painter<'_>, _t: f64, _o: &Opts) {
    p.light(0.0, 0.0, 0xffff_ffff, 1.0);
    p.light(5.0, 0.0, 0, 1.0);
    p.light(-3.0, 0.0, 0, 1.0);
    p.light(0.0, -3.0, 0, 1.0);
    p.light(0.0, 2.0, 0, 1.0);
}

static LAMP: Effect = Effect {
    meta: Meta { name: "test-lamp", canvas: pixelfx::fixed!(size: [16.0, 8.0], origin: [4.0, 4.0]), ..DOT_META },
    draw: Some(lamp),
    ..Effect::EMPTY
};

#[test]
fn a_lights_rect_is_found_by_its_colour_not_by_a_lit_black_pixel_at_its_edge() {
    let mut bake = Bake::new(&LAMP, &RenderOpts::default());
    assert!(bake.step());
    assert_eq!(bake.frame().drawn_box(Layer::Light).map(|r| (r.w, r.h)), Some((9, 6)), "the painter's box reaches the black pixels");
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &LAMP, "{}", 0);
    run_steps(&mut b);
    let layers = &b.uploader().frames[&(set(&b, &k), 0)];
    assert_eq!(layers.iter().map(|l| (l.layer, l.rect)).collect::<Vec<_>>(), [(Layer::Light, rect(4, 4, 1, 1))]);
}

#[test]
fn a_frame_larger_than_the_device_allows_fails_before_any_texture() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &TOO_LARGE, "{}", 0);
    assert_eq!(b.entry(&k).unwrap().state, State::Failed(BakeError::Upload(UploadError::TooLarge)));
    assert!(b.uploader().ops.is_empty());
}

#[test]
fn a_cancelled_bake_frees_its_set_and_its_slot() {
    let mut b = Baker::new(BakerConfig { max_open_bakes: Some(1), ..config(0) }, Fake::rd(), Route::Rd);
    let a = attach(&mut b, &DOT, "{}", 0);
    let c = attach(&mut b, &DOT, "{}", 1);
    let (sa, sc) = (set(&b, &a), set(&b, &c));
    assert!(b.step());
    assert!(!b.uploader().ops.contains(&Op::Create(sc)));
    b.unpin(&a);
    assert!(b.entry(&a).is_none());
    assert!(b.uploader().ops.contains(&Op::Free(sa)));
    // the freed slot went to the waiting bake, which creates its canvas in the next tick
    assert_eq!(b.stats().open_bakes, 1);
    b.tick();
    assert!(b.uploader().ops.contains(&Op::Create(sc)));
    // dropping its last pin is no replaced look: not a wasted bake
    assert_eq!((b.stats().wasted_bakes, b.stats().open_bakes), (0, 1));
    run_steps(&mut b);
    assert!(resident(&b, &c));
    assert!(!painted_frames(&b).iter().any(|&(s, _)| s == sa));
}

#[test]
fn open_bakes_never_hold_more_canvases_than_their_slots() {
    let mut b = Baker::new(BakerConfig { max_open_bakes: Some(2), ..config(2) }, Fake::rd(), Route::Rd);
    let keys: Vec<CacheKey> = (0..10).map(|v| attach(&mut b, &DOT, "{}", v)).collect();
    tick_until(&mut b, |b| {
        assert!(b.stats().open_bakes <= 2);
        keys.iter().all(|k| resident(b, k))
    });
    assert!(b.uploader().most_canvases <= 2, "{} canvases", b.uploader().most_canvases);
}

#[test]
fn in_flight_frames_never_evict_a_released_set() {
    let mut b = Baker::new(BakerConfig { vram_budget_bytes: 100, ..config(0) }, Fake::rd(), Route::Rd);
    let x = attach(&mut b, &DOT, "{}", 0);
    run_steps(&mut b);
    assert!(resident(&b, &x));
    assert!(b.stats().resident_bytes <= 100);
    b.unpin(&x);
    attach(&mut b, &HUGE, "{}", 1);
    attach(&mut b, &HUGE, "{}", 2);
    assert!(b.step());
    b.tick();
    assert!(b.stats().in_flight_bytes > 100);
    assert!(b.entry(&x).is_some());
    assert_eq!(b.stats().evictions, 0);
}

#[test]
fn admitted_bytes_stay_within_the_cap_but_for_the_progress_exception() {
    let budget = BudgetConfig { start: 100 << 10, floor: 64 << 10, ceiling: 200 << 10, target_ms: 1.0 };
    let mut b = Baker::new(BakerConfig { budget: Some(budget), ..config(2) }, Fake::rd(), Route::Rd);
    let mut keys: Vec<CacheKey> = (0..19).map(|v| attach(&mut b, &BIG, "{}", v)).collect();
    keys.push(attach(&mut b, &HUGE, "{}", 0));
    let reports = tick_until(&mut b, |b| keys.iter().all(|k| resident(b, k)));
    for r in &reports {
        assert!(r.admitted_bytes <= r.cap_bytes || r.admitted_ops == 1, "{r:?}");
        assert_eq!(r.flush.bytes, r.admitted_bytes);
    }
    assert!(reports.iter().any(|r| r.admitted_bytes > r.cap_bytes), "no op larger than the cap went alone");
}

#[test]
fn a_frame_larger_than_the_cap_goes_alone_and_creating_a_set_is_free() {
    let budget = BudgetConfig { start: 64 << 10, floor: 64 << 10, ceiling: 64 << 10, target_ms: 1.0 };
    let mut b = Baker::new(BakerConfig { budget: Some(budget), ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &HUGE, "{}", 0);
    while b.step() {}
    let first = b.tick();
    // the set is created and one 512 KiB frame (the progress exception) goes in this game frame; the rest wait
    assert_eq!(b.uploader().count(|o| matches!(o, Op::Create(_))), 1);
    assert_eq!((painted_frames(&b).len(), first.admitted_bytes), (1, 2 * 256 * 256 * 4));
    run_steps(&mut b);
    assert!(resident(&b, &k));
}

/// Nothing in the first frame, a whole-canvas slab (512 KiB with the Light) in the others.
fn late_slab(p: &mut Painter<'_>, t: f64, _o: &Opts) {
    if (t * 30.0).round() >= 1.0 {
        slab(p, 128.0);
    }
}

static LATE_SLAB: Effect = Effect {
    meta: Meta { name: "test-late-slab", canvas: pixelfx::fixed!(size: [256.0, 256.0], origin: [128.0, 128.0]), ..DOT_META },
    draw: Some(late_slab),
    ..Effect::EMPTY
};

#[test]
fn a_blank_frame_costs_nothing_and_leaves_the_progress_exception_to_the_first_charged_frame() {
    let budget = BudgetConfig { start: 64 << 10, floor: 64 << 10, ceiling: 64 << 10, target_ms: 1.0 };
    let mut b = Baker::new(BakerConfig { budget: Some(budget), ..config(0) }, Fake::rd(), Route::Rd);
    attach(&mut b, &LATE_SLAB, "{}", 0);
    while b.step() {}
    let first = b.tick();
    assert_eq!(painted_frames(&b).len(), 2, "the blank frame and the first slab, which is over the cap on its own: {first:?}");
    assert_eq!(first.admitted_bytes, 2 * 256 * 256 * 4);
}

#[test]
fn a_frame_is_charged_its_drawn_rects_not_its_canvas() {
    // One whole-canvas frame (Base and Light, 512 KiB) is far above the 64 KiB cap; the rects are 8 bytes a frame.
    let budget = BudgetConfig { start: 64 << 10, floor: 64 << 10, ceiling: 64 << 10, target_ms: 1.0 };
    let mut b = Baker::new(BakerConfig { budget: Some(budget), ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &SPECK, "{}", 0);
    while b.step() {}
    let first = b.tick();
    assert_eq!(painted_frames(&b).len(), 4, "every frame went in one game frame under the cap: {first:?}");
    let sent: usize = b.uploader().frames.values().flatten().map(|l| l.bytes.len()).sum();
    assert_eq!(sent, 4 * 8, "a Base pixel and a Light pixel a frame");
    // the frames, then the two packed pages (a 4 x 1 page of each layer), all inside the cap
    assert_eq!(first.admitted_bytes, sent + 2 * 4 * 4);
    assert!(first.admitted_bytes <= first.cap_bytes);
    run_steps(&mut b);
    assert!(resident(&b, &k));
}

#[test]
fn the_cap_learns_from_uploaded_bytes_while_pages_are_charged() {
    // Frames upload at 0.2 ms/MiB, so a 1 ms target settles near 5 MiB; pages are charged but cost the batch nothing
    // and are not reported, so they must not pull the cap off that.
    let budget = BudgetConfig { start: 1 << 20, floor: 64 << 10, ceiling: 64 << 20, target_ms: 1.0 };
    let fake = Fake { uploaded_only: true, ..Fake::rd() };
    let mut b = Baker::new(BakerConfig { budget: Some(budget), max_open_bakes: Some(8), ..config(0) }, fake, Route::Rd);
    let keys: Vec<CacheKey> = (0..120).map(|v| attach(&mut b, &HUGE, "{}", v)).collect();
    run_steps(&mut b);
    assert!(keys.iter().all(|k| resident(&b, k)));
    let (cap, want) = (b.stats().upload_cap_bytes as f64, 5.0 * MIB);
    assert!((cap - want).abs() < 0.15 * want, "cap {cap} vs {want}");
}

#[test]
fn the_compatibility_route_gets_packed_cpu_pages_of_the_drawn_boxes() {
    let mut b = Baker::new(config(0), Fake::rs(), Route::Rs);
    let k = attach(&mut b, &DOT, r#"{ "n": 2 }"#, 0);
    assert!(b.sheet(&k).is_none());
    run_steps(&mut b);
    assert!(resident(&b, &k));
    let s = set(&b, &k);
    assert!(b.uploader().ops.contains(&Op::Complete(s)));
    let sheet = &b.uploader().sheets[&s];
    let layout = &sheet.layout;
    assert_eq!(b.sheet(&k), Some(&**layout));
    // Base: the red pixel at the pivot (4, 4) plus 2; Light: the pivot. One 4×1 page each.
    assert_eq!(layout.pages.iter().map(|p| (p.layer, p.size)).collect::<Vec<_>>(), [(Layer::Base, [4, 1]), (Layer::Light, [4, 1])]);
    let pages = sheet.pages.as_ref().unwrap();
    for f in 0..4 {
        let base = layout.cell(f, Layer::Base).unwrap();
        assert_eq!(base.rect, Rect { x: 6, y: 4, w: 1, h: 1 });
        let x = base.at[0] as usize * 4;
        assert_eq!(pages[base.page][x..x + 4], [255, 0, 0, 255]);
        let light = layout.cell(f, Layer::Light).unwrap();
        assert_eq!((light.rect.x, light.rect.y), (4, 4));
        assert_eq!(pages[light.page][light.at[0] as usize * 4 + 3], 255);
    }
    assert_eq!(b.stats().cpu_atlas_bytes, 0);
    assert_eq!(b.stats().resident_bytes, 2 * 4 * 4, "the packed pages");
}

#[test]
fn post_paint_sees_colour_layers_only() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let post = Arc::new(move |layer: Layer, px: &mut [u8], _w: u32, _h: u32| {
        log.lock().unwrap().push(layer);
        px.fill(7);
    });
    let mut b = Baker::new(BakerConfig { post_paint: Some(post), ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &DOT, "{}", 0);
    run_steps(&mut b);
    assert_eq!(*seen.lock().unwrap(), [Layer::Base; 4]);
    let frame = &b.uploader().frames[&(set(&b, &k), 0)];
    assert_eq!(frame[0].layer, Layer::Base);
    assert!(frame[0].bytes.iter().all(|&v| v == 7));
    assert!(frame[1].bytes.iter().any(|&v| v != 7));
}

#[test]
fn idle_workers_share_a_draw_only_bake() {
    let mut b = Baker::new(config(2), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &SPLIT, "{}", 0);
    tick_until(&mut b, |b| resident(b, &k));
    let threads: HashSet<String> = SPLIT_THREADS.lock().unwrap().iter().cloned().collect();
    assert_eq!(threads.len(), 2, "{threads:?}");
}

static AHEAD_DRAWS: AtomicUsize = AtomicUsize::new(0);

fn ahead(p: &mut Painter<'_>, t: f64, o: &Opts) {
    AHEAD_DRAWS.fetch_add(1, Ordering::SeqCst);
    huge(p, t, o);
}

static FILL_DRAWS: AtomicUsize = AtomicUsize::new(0);

fn fill(p: &mut Painter<'_>, t: f64, o: &Opts) {
    FILL_DRAWS.fetch_add(1, Ordering::SeqCst);
    huge(p, t, o);
}

/// Draw-only, 512 KiB sheet frames (two 256 × 256 layers), 16 of them.
const AHEAD_META: Meta = Meta { name: "test-ahead", canvas: pixelfx::fixed!(size: [256.0, 256.0], origin: [128.0, 128.0]), duration: 0.5, ..DOT_META };
static AHEAD: Effect = Effect { meta: AHEAD_META, draw: Some(ahead), ..Effect::EMPTY };
static FILL: Effect = Effect { meta: Meta { name: "test-fill", ..AHEAD_META }, draw: Some(fill), ..Effect::EMPTY };

/// A cap whose ceiling is one `AHEAD` frame, so workers paint at most two of them ahead of the uploader.
fn one_frame_cap(workers: usize) -> BakerConfig {
    let budget = BudgetConfig { start: 512 << 10, floor: 256 << 10, ceiling: 512 << 10, target_ms: 1.0 };
    BakerConfig { budget: Some(budget), ..config(workers) }
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn workers_paint_at_most_twice_the_cap_ceiling_ahead_of_the_uploader() {
    let mut b = Baker::new(one_frame_cap(2), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &AHEAD, "{}", 0);
    let frames = b.plan(&k).unwrap().frames;
    assert!(frames >= 8, "{frames} frames");
    // No tick yet, so the uploader takes nothing: two frames fill the room, and each worker may have started one
    // more while the first of them was still being painted.
    wait_for("the first two frames", || AHEAD_DRAWS.load(Ordering::SeqCst) >= 2);
    thread::sleep(Duration::from_millis(100));
    let drawn = AHEAD_DRAWS.load(Ordering::SeqCst);
    assert!(drawn <= 3, "{drawn} of {frames} frames painted before the uploader took any");
    // the uploader takes frames every tick, and the workers paint on
    tick_until(&mut b, |b| resident(b, &k));
}

#[test]
fn frames_of_a_cancelled_bake_give_their_room_back() {
    let mut b = Baker::new(one_frame_cap(2), Fake::rd(), Route::Rd);
    let full = attach(&mut b, &FILL, "{}", 0);
    wait_for("the room to fill", || FILL_DRAWS.load(Ordering::SeqCst) >= 2);
    // cancelled before any tick: its painted frames are still in the channel and leave at the next drain
    b.unpin(&full);
    let k = attach(&mut b, &DOT, "{}", 0);
    tick_until(&mut b, |b| resident(b, &k));
}

#[test]
fn uploads_count_the_layers_of_each_frame_and_batch_ms_sums_the_reports() {
    // ROVER draws on Back twice, Base four times, Front three times and the Light four times: 13 uploads in 4 frames.
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &ROVER, "{}", 0);
    let reports = run_steps(&mut b);
    assert!(resident(&b, &k));
    let per_tick: Vec<usize> = reports.iter().map(|r| r.admitted_uploads).collect();
    assert_eq!(per_tick.iter().sum::<usize>(), 13);
    let s = b.stats();
    assert_eq!((s.uploads, s.most_uploads_in_a_tick), (13, per_tick.iter().copied().max().unwrap()));
    let reported: f64 = reports.iter().filter_map(|r| r.flush.batch_ms).sum();
    assert!(reported > 0.0 && (s.batch_ms_total - reported).abs() < 1e-9, "{} vs {reported}", s.batch_ms_total);
}

#[test]
fn stats_counters_move_on_their_events() {
    let mut b = Baker::new(BakerConfig { vram_budget_bytes: 0, ..config(0) }, Fake::rd(), Route::Rd);
    let a = attach(&mut b, &DOT, "{}", 0);
    let s = b.stats();
    assert_eq!((s.misses, s.hits), (1, 0));
    assert_eq!(s.in_flight_bytes, 0, "nothing painted yet");
    assert!(b.step());
    b.tick();
    assert_eq!(b.stats().in_flight_bytes, 2 * 4, "one frame: a Base pixel and a Light pixel");
    b.request(&DOT, look(&DOT, "{}"), 0);
    assert_eq!(b.stats().hits, 1);
    run_steps(&mut b);
    let s = b.stats();
    assert!(s.resident_bytes > 0);
    assert_eq!((s.pinned_bytes, s.in_flight_bytes, s.evictions), (s.resident_bytes, 0, 0));
    b.unpin(&a);
    assert_eq!(b.stats().pinned_bytes, 0);
    b.tick();
    assert_eq!((b.stats().evictions, b.stats().resident_bytes), (1, 0));
    attach(&mut b, &DOT, "{}", 0);
    assert_eq!((b.stats().misses, b.stats().rebakes_after_eviction), (2, 1));
    attach(&mut b, &PANICS, "{}", 0);
    run_steps(&mut b);
    assert_eq!(b.stats().failed, 1);
    let w = attach(&mut b, &DOT, "{}", 5);
    b.unpin_replaced(&w);
    assert_eq!(b.stats().wasted_bakes, 1);
    b.look_changed();
    assert_eq!(b.stats().look_changes, 1);
}

#[test]
fn pinned_bytes_over_the_budget_log_once_per_occurrence() {
    let mut b = Baker::new(BakerConfig { vram_budget_bytes: 1, ..config(0) }, Fake::rd(), Route::Rd);
    let over = |reports: &[TickReport]| warnings(reports, "VRAM budget").count();
    let a = attach(&mut b, &DOT, "{}", 0);
    let mut reports = run_steps(&mut b);
    reports.extend((0..3).map(|_| b.tick()));
    assert_eq!(over(&reports), 1);
    b.unpin(&a);
    let reports: Vec<_> = (0..3).map(|_| b.tick()).collect();
    assert_eq!((over(&reports), b.stats().evictions), (0, 1));
    attach(&mut b, &DOT, "{}", 1);
    let mut reports = run_steps(&mut b);
    reports.extend((0..3).map(|_| b.tick()));
    assert_eq!(over(&reports), 1);
}

#[test]
fn shutdown_joins_every_worker_while_a_sim_bake_is_mid_frame() {
    let mut b = Baker::new(config(2), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &SLOW, "{}", 0);
    let s = set(&b, &k);
    let start = Instant::now();
    while !SLOW_STARTED.load(Ordering::SeqCst) {
        assert!(start.elapsed() < Duration::from_secs(10), "the slow bake never started");
        thread::sleep(Duration::from_millis(1));
    }
    b.shutdown();
    let painted = SLOW_FRAMES.load(Ordering::SeqCst);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(SLOW_FRAMES.load(Ordering::SeqCst), painted, "a worker still paints after shutdown");
    assert!(SLOW_THREAD.lock().unwrap().as_deref().is_some_and(|n| n.starts_with("pixelfx-bake-")));
    assert!(b.uploader().ops.contains(&Op::Free(s)));
    assert_eq!(b.stats().open_bakes, 0);
}

#[test]
fn a_set_the_device_refused_is_tombstoned_freed_and_releases_its_slot() {
    let fake = Fake::rd();
    let refuse = Arc::clone(&fake.refuse);
    let mut b = Baker::new(config(0), fake, Route::Rd);
    let done = attach(&mut b, &DOT, "{}", 0);
    run_steps(&mut b);
    assert!(resident(&b, &done));
    let open = attach(&mut b, &DOT, "{}", 1);
    b.tick();
    let (sd, so) = (set(&b, &done), set(&b, &open));
    assert!(b.uploader().ops.contains(&Op::Create(so)));
    let refused = UploadError::Device("invalid RID".into());
    refuse.lock().unwrap().extend([(sd, refused.clone()), (so, refused.clone())]);
    let r = b.tick();
    for k in [&done, &open] {
        assert_eq!(b.entry(k).unwrap().state, State::Failed(BakeError::Upload(refused.clone())));
    }
    assert!(b.uploader().ops.contains(&Op::Free(sd)) && b.uploader().ops.contains(&Op::Free(so)));
    assert_eq!(warnings(std::slice::from_ref(&r), "invalid RID").count(), 2);
    let s = b.stats();
    assert_eq!((s.failed, s.open_bakes, s.resident_bytes, s.pinned_bytes, s.in_flight_bytes), (2, 0, 0, 0, 0));
    // a tombstone reported again changes nothing
    refuse.lock().unwrap().push((sd, refused));
    let r = b.tick();
    assert!(r.warnings.is_empty());
    assert_eq!(b.stats().failed, 2);
}

#[test]
fn only_a_look_replaced_before_its_first_frame_is_a_wasted_bake() {
    let mut b = Baker::new(config(0), Fake::rd(), Route::Rd);
    let early = attach(&mut b, &DOT, "{}", 0);
    b.unpin_replaced(&early);
    assert_eq!(b.stats().wasted_bakes, 1);
    let r = b.tick();
    assert_eq!(warnings(std::slice::from_ref(&r), "replaced before its first frame").count(), 1);
    // replaced once its first frame showed: not wasted
    let shown = attach(&mut b, &DOT, "{}", 1);
    assert!(b.step());
    b.tick();
    assert!(b.frame_ready(&shown, 0));
    b.unpin_replaced(&shown);
    // a play ending or a detach before the first frame: not wasted
    let dropped = attach(&mut b, &DOT, "{}", 2);
    b.unpin(&dropped);
    assert_eq!(b.stats().wasted_bakes, 1);
}

#[test]
fn shutdown_frees_sets_in_set_order() {
    let mut b = Baker::new(BakerConfig { max_open_bakes: Some(16), ..config(0) }, Fake::rd(), Route::Rd);
    let keys: Vec<CacheKey> = (0..12).map(|v| attach(&mut b, &DOT, "{}", v)).collect();
    run_steps(&mut b);
    let mut want: Vec<SetId> = keys.iter().map(|k| set(&b, k)).collect();
    want.sort_unstable();
    b.shutdown();
    let freed: Vec<SetId> = b
        .uploader()
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Free(s) => Some(*s),
            _ => None,
        })
        .collect();
    assert_eq!(freed, want);
}

static PLODDING_DRAWS: AtomicUsize = AtomicUsize::new(0);

struct Plodding;

impl Sim for Plodding {
    fn draw(&mut self, p: &mut Painter<'_>, _t: f64, _o: &Opts) {
        thread::sleep(Duration::from_millis(20));
        PLODDING_DRAWS.fetch_add(1, Ordering::SeqCst);
        p.px(0.0, 0.0, RED);
    }
}

fn plodding(_: &Opts) -> Box<dyn Sim> {
    Box::new(Plodding)
}

/// One second of 20 ms sim frames.
static PLODDING: Effect =
    Effect { meta: Meta { name: "test-plodding", duration: 1.0, ..DOT_META }, create: Some(plodding), ..Effect::EMPTY };

#[test]
fn a_playing_bake_takes_a_worker_from_running_sim_bakes() {
    let mut b = Baker::new(config(2), Fake::rd(), Route::Rd);
    let sims = [attach(&mut b, &PLODDING, "{}", 0), attach(&mut b, &PLODDING, "{}", 1)];
    let frames = b.plan(&sims[0]).unwrap().frames;
    assert!(frames >= 20, "{frames} sim frames");
    // both workers are inside the sims
    tick_until(&mut b, |_| PLODDING_DRAWS.load(Ordering::SeqCst) >= 4);
    let dot = attach(&mut b, &DOT, "{}", 0);
    b.mark_playing(&dot);
    tick_until(&mut b, |b| b.frame_ready(&dot, 0));
    let drawn = PLODDING_DRAWS.load(Ordering::SeqCst);
    assert!(drawn < frames, "the playing bake waited for the sims: {drawn} of {} sim frames drawn first", 2 * frames);
    // the sims resume where they yielded
    tick_until(&mut b, |b| sims.iter().all(|k| resident(b, k)));
}

static HANG_STARTED: AtomicBool = AtomicBool::new(false);
static HANG_RELEASE: AtomicBool = AtomicBool::new(false);

fn hang(p: &mut Painter<'_>, t: f64, o: &Opts) {
    HANG_STARTED.store(true, Ordering::SeqCst);
    let start = Instant::now();
    while !HANG_RELEASE.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(30) {
        thread::sleep(Duration::from_millis(5));
    }
    dot(p, t, o);
}

/// A draw-only effect whose frames do not return until the test lets them.
static HANG: Effect = Effect { meta: Meta { name: "test-hang", ..DOT_META }, draw: Some(hang), ..Effect::EMPTY };

#[test]
fn shutdown_detaches_workers_stuck_in_a_hung_effect() {
    let mut b = Baker::new(config(2), Fake::rd(), Route::Rd);
    let k = attach(&mut b, &HANG, "{}", 0);
    let s = set(&b, &k);
    let start = Instant::now();
    while !HANG_STARTED.load(Ordering::SeqCst) {
        assert!(start.elapsed() < Duration::from_secs(10), "the hung bake never started");
        thread::sleep(Duration::from_millis(1));
    }
    let start = Instant::now();
    let warned = b.shutdown();
    let took = start.elapsed();
    HANG_RELEASE.store(true, Ordering::SeqCst);
    let deadline = pixelfx_baker::baker::JOIN_DEADLINE;
    assert!(took >= deadline && took < deadline + Duration::from_secs(1), "shutdown took {took:?}");
    assert_eq!(warned.iter().filter(|w| w.contains("detached")).count(), 1, "{warned:?}");
    assert!(b.uploader().ops.contains(&Op::Free(s)));
    assert!(b.shutdown().is_empty());
}

#[test]
fn a_base_layer_that_emits_gets_an_r8_page_of_the_colour_pages_layout() {
    let mut b = Baker::new(config(0), Fake::rs(), Route::Rs);
    let k = attach(&mut b, &GLOW, r#"{ "n": 0 }"#, 0);
    run_steps(&mut b);
    assert!(resident(&b, &k));
    let s = set(&b, &k);
    let sheet = &b.uploader().sheets[&s];
    let layout = &sheet.layout;
    let formats = layout.pages.iter().map(|p| (p.layer, p.size, p.format)).collect::<Vec<_>>();
    assert_eq!(
        formats,
        [(Layer::Base, [12, 1], PageFormat::Rgba8), (Layer::Light, [4, 1], PageFormat::Rgba8), (Layer::Base, [12, 1], PageFormat::R8)],
        "colour pages first, then the emission page of the Base page; the light has none"
    );
    assert_eq!((layout.emit_page(0), layout.emit_page(1), layout.emit_page(2)), (Some(2), None, None));
    assert_eq!((layout.colour_page(2), layout.colour_page(0)), (Some(0), None));
    let pages = sheet.pages.as_ref().unwrap();
    assert_eq!(pages.iter().map(Vec::len).collect::<Vec<_>>(), [48, 16, 12], "an emission pixel is one byte");
    for f in 0..4 {
        let (colour, emit) = (layout.cell(f, Layer::Base).unwrap(), layout.emit_cell(f, Layer::Base).unwrap());
        assert_eq!((emit.page, emit.at, emit.rect), (2, colour.at, colour.rect));
        assert_eq!(layout.emit_cell(f, Layer::Light), None);
        let sent = b.uploader().frames[&(s, f)].iter().find(|l| l.layer == Layer::Base).unwrap();
        let sent_emit = sent.emit.as_ref().expect("the glowing pixel emits");
        let x = colour.at[0] as usize;
        assert_eq!(pages[2][x..x + 3], **sent_emit, "frame {f}: the emission bytes sit where the colour does");
        assert!(sent_emit[0] > 0 && sent_emit[1] == 0 && sent_emit[2] == 0, "only the glowing pixel emits: {sent_emit:?}");
        assert_eq!(pages[0][x * 4..x * 4 + 4], [255, 0, 0, 255]);
        assert!(b.uploader().frames[&(s, f)].iter().filter(|l| l.layer == Layer::Light).all(|l| l.emit.is_none()));
    }
    assert_eq!(layout.cells_on(2).collect::<Vec<_>>(), layout.cells_on(0).collect::<Vec<_>>());
}

#[test]
fn a_look_without_glow_gets_no_emission_page() {
    let mut b = Baker::new(config(0), Fake::rs(), Route::Rs);
    let k = attach(&mut b, &DOT, r#"{ "n": 2 }"#, 0);
    run_steps(&mut b);
    let layout = &b.uploader().sheets[&set(&b, &k)].layout;
    assert!(layout.pages.iter().all(|p| p.format == PageFormat::Rgba8));
    assert!((0..layout.pages.len()).all(|p| layout.emit_page(p).is_none()));
    assert!(b.uploader().frames.values().flatten().all(|l| l.emit.is_none()));
}

#[test]
fn emission_costs_a_byte_a_pixel_in_the_frames_the_pages_the_budget_and_the_resident_bytes() {
    let mut b = Baker::new(BakerConfig { vram_budget_bytes: 0, ..config(0) }, Fake::rd(), Route::Rd);
    let k = attach(&mut b, &GLOW, r#"{ "n": 0 }"#, 0);
    assert!(b.step());
    b.tick();
    // a frame: Base 3 x 1 (12 colour + 3 emission bytes) and the light pixel (4)
    assert_eq!(b.stats().in_flight_bytes, 12 + 3 + 4);
    let admitted = run_steps(&mut b).iter().map(|r| r.admitted_bytes).sum::<usize>() + 19;
    // 4 frames of 19, then the pages: Base 12 x 1 (48), its emission page (12), the light (16)
    assert_eq!(admitted, 4 * 19 + 48 + 12 + 16);
    let s = b.stats();
    assert_eq!((s.resident_bytes, s.in_flight_bytes), (48 + 12 + 16, 0));
    b.unpin(&k);
    b.tick();
    assert_eq!((b.stats().evictions, b.stats().resident_bytes), (1, 0), "eviction frees the emission page with the rest");
}

#[test]
fn the_cut_after_post_paint_takes_the_emission_with_the_colour_row_by_row() {
    let hook = Arc::new(|_l: Layer, px: &mut [u8], w: u32, h: u32| {
        // clears the first column and the first row
        for y in 0..h as usize {
            for x in 0..w as usize {
                if x == 0 || y == 0 {
                    px[(y * w as usize + x) * 4..][..4].fill(0);
                }
            }
        }
    });
    let frame = |config: BakerConfig| {
        let mut b = Baker::new(config, Fake::rd(), Route::Rd);
        let k = attach(&mut b, &TIERS, "{}", 0);
        run_steps(&mut b);
        b.uploader().frames[&(set(&b, &k), 0)].iter().find(|l| l.layer == Layer::Base).unwrap().clone()
    };
    let whole = frame(config(0));
    let cut = frame(BakerConfig { post_paint: Some(hook), ..config(0) });
    assert_eq!((whole.rect, cut.rect), (rect(4, 4, 3, 3), rect(5, 5, 2, 2)));
    let all = whole.emit.expect("every pixel emits");
    let want: Vec<u8> = [4, 5, 7, 8].iter().map(|&i| all[i]).collect();
    assert_eq!(*cut.emit.expect("what is left still emits"), *want);
    assert!(want.windows(2).all(|w| w[0] != w[1]), "the pixels differ, so a wrong row would show: {want:?}");
}
