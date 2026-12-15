use pixelfx::core::Layer;
use pixelfx::core::math::Rect;
use pixelfx_baker::{PAGE_WIDTH, PageFormat, PageLayout, SheetLayout, TextureRef, UploadError, atlas_pages};

const MIB: usize = 1024 * 1024;

fn page(first_frame: usize, frames: usize, cols: u32, rows: u32) -> PageLayout {
    PageLayout { first_frame, frames, cols, rows }
}

/// Pages cover every frame once, in order, and stay within both limits
/// (a page of one frame may exceed `max_page_bytes`).
fn check(pages: &[PageLayout], frames: usize, cell: [u32; 2], max_tex: u32, max_bytes: usize) {
    let mut next = 0;
    for p in pages {
        assert_eq!(p.first_frame, next);
        assert!(p.frames <= (p.cols * p.rows) as usize);
        let [w, h] = p.size(cell);
        assert!(w <= max_tex && h <= max_tex);
        assert!(p.frames == 1 || p.bytes(cell, PageFormat::Rgba8) <= max_bytes);
        next += p.frames;
    }
    assert_eq!(next, frames);
}

#[test]
fn a_small_sheet_fits_one_page() {
    let pages = atlas_pages(10, [64, 64], 4096, 8 * MIB).unwrap();
    assert_eq!(pages, [page(0, 10, 10, 1)]);
}

#[test]
fn pages_split_by_max_texture_size() {
    let pages = atlas_pages(20, [100, 100], 300, 8 * MIB).unwrap();
    assert_eq!(pages, [page(0, 9, 3, 3), page(9, 9, 3, 3), page(18, 2, 2, 1)]);
    check(&pages, 20, [100, 100], 300, 8 * MIB);
}

#[test]
fn pages_split_by_max_page_bytes() {
    // 64×64 RGBA8 cells are 16 KiB: four fit a 64 KiB page.
    let pages = atlas_pages(10, [64, 64], 4096, 64 * 1024).unwrap();
    assert_eq!(pages, [page(0, 4, 4, 1), page(4, 4, 4, 1), page(8, 2, 2, 1)]);
    check(&pages, 10, [64, 64], 4096, 64 * 1024);

    // Rows stop at the byte cap too: 16 cells per 256 KiB page, four wide by the texture limit.
    let pages = atlas_pages(40, [64, 64], 256, 256 * 1024).unwrap();
    assert_eq!(pages, [page(0, 16, 4, 4), page(16, 16, 4, 4), page(32, 8, 4, 2)]);
    check(&pages, 40, [64, 64], 256, 256 * 1024);
}

#[test]
fn a_frame_larger_than_the_page_cap_gets_its_own_page() {
    let pages = atlas_pages(3, [1024, 1024], 16384, MIB).unwrap();
    assert_eq!(pages, [page(0, 1, 1, 1), page(1, 1, 1, 1), page(2, 1, 1, 1)]);
}

#[test]
fn a_frame_larger_than_the_texture_limit_is_too_large() {
    assert_eq!(atlas_pages(1, [4097, 10], 4096, 8 * MIB), Err(UploadError::TooLarge));
    assert_eq!(atlas_pages(1, [10, 4097], 4096, 8 * MIB), Err(UploadError::TooLarge));
    assert!(atlas_pages(1, [4096, 4096], 4096, 8 * MIB).is_ok());
}

#[test]
fn varied_sheets_stay_within_the_limits() {
    for &(frames, cell, max_tex, max_bytes) in &[
        (1usize, [1u32, 1u32], 1u32, 4usize),
        (120, [200, 150], 2048, 4 * MIB),
        (77, [333, 17], 1000, MIB),
        (64, [3200, 2880], 16384, 8 * MIB),
        (5, [7, 900], 1024, 100_000),
    ] {
        let pages = atlas_pages(frames, cell, max_tex, max_bytes).unwrap();
        check(&pages, frames, cell, max_tex, max_bytes);
    }
}

#[test]
fn no_frames_give_no_pages() {
    assert_eq!(atlas_pages(0, [64, 64], 4096, MIB), Ok(Vec::new()));
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

/// Every box has a cell holding exactly it, inside a page of its layer, within the limits (but for a box larger than
/// they allow, alone on its page), and no two cells of a page overlap.
fn check_sheet(sheet: &SheetLayout, boxes: &[[Option<Rect>; 4]], max_tex: u32, max_bytes: usize) {
    let width = PAGE_WIDTH.min(max_tex);
    let mut placed: Vec<Vec<(u32, u32, u32, u32)>> = vec![Vec::new(); sheet.pages.len()];
    for (i, b) in boxes.iter().enumerate() {
        for layer in Layer::ALL {
            let cell = sheet.cell(i, layer);
            let Some(r) = b[layer as usize] else {
                assert_eq!(cell, None);
                continue;
            };
            let c = cell.expect("a drawn box has a cell");
            assert_eq!(c.rect, r);
            let page = sheet.pages[c.page];
            assert_eq!(page.layer, layer);
            let (x0, y0, x1, y1) = (c.at[0], c.at[1], c.at[0] + r.w as u32, c.at[1] + r.h as u32);
            assert!(x1 <= page.size[0] && y1 <= page.size[1]);
            placed[c.page].push((x0, y0, x1, y1));
        }
    }
    for (page, cells) in sheet.pages.iter().zip(&placed) {
        assert!(!cells.is_empty(), "no empty page");
        if cells.len() > 1 {
            assert!(page.size[0] <= width && page.size[1] <= max_tex && page.bytes() <= max_bytes);
        }
        for (n, a) in cells.iter().enumerate() {
            for b in &cells[n + 1..] {
                assert!(a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1, "cells {a:?} and {b:?} overlap");
            }
        }
    }
    assert_eq!(sheet.bytes(), sheet.pages.iter().map(|p| p.bytes()).sum::<usize>());
}

/// Boxes of varied sizes, some layers empty in some frames.
fn varied(frames: usize) -> Vec<[Option<Rect>; 4]> {
    (0..frames)
        .map(|i| {
            let n = i as i32;
            [
                (i % 3 != 0).then(|| rect(n % 7, 2, 20 + n * 13 % 150, 30 + n * 7 % 120)),
                Some(rect(1, n % 5, 5 + n * 31 % 200, 9 + n * 17 % 90)),
                None,
                (i % 5 != 1).then(|| rect(3, 3, 40 + n % 60, 40)),
            ]
        })
        .collect()
}

#[test]
fn packed_sheets_hold_every_drawn_box_once_within_the_limits() {
    for &(frames, max_tex, max_bytes) in &[(1usize, 4096u32, 8 * MIB), (160, 16384, 8 * MIB), (160, 2048, MIB), (90, 512, 256 * 1024)] {
        let boxes = varied(frames);
        let sheet = SheetLayout::pack(&boxes, max_tex, max_bytes).unwrap();
        assert_eq!(sheet.frames(), frames);
        check_sheet(&sheet, &boxes, max_tex, max_bytes);
    }
}

#[test]
fn each_layer_gets_pages_of_its_own_and_empty_layers_none() {
    let boxes = vec![[Some(rect(0, 0, 10, 10)), None, None, Some(rect(2, 2, 4, 4))]; 3];
    let sheet = SheetLayout::pack(&boxes, 4096, 8 * MIB).unwrap();
    assert_eq!(sheet.pages.iter().map(|p| (p.layer, p.size)).collect::<Vec<_>>(), [(Layer::Back, [30, 10]), (Layer::Light, [12, 4])]);
    assert_eq!(sheet.cells_on(1).map(|(i, c)| (i, c.at)).collect::<Vec<_>>(), [(0, [0, 0]), (1, [4, 0]), (2, [8, 0])]);
    assert_eq!(sheet.cell(1, Layer::Base), None);
    assert_eq!(sheet.cell(3, Layer::Back), None, "past the last frame");
}

#[test]
fn shelves_wrap_at_the_page_width_and_pages_at_the_byte_cap() {
    // 300×100 boxes: three to a shelf on a 1024-wide page; a 1 MiB page holds two shelves (256 rows).
    let boxes = vec![[None, Some(rect(0, 0, 300, 100)), None, None]; 8];
    let sheet = SheetLayout::pack(&boxes, 4096, 1024 * 1024).unwrap();
    assert_eq!(sheet.pages.iter().map(|p| p.size).collect::<Vec<_>>(), [[900, 200], [600, 100]]);
    assert_eq!(sheet.cell(3, Layer::Base).unwrap().at, [0, 100]);
    assert_eq!(sheet.cell(6, Layer::Base).unwrap().page, 1);
}

#[test]
fn a_box_larger_than_a_page_gets_one_sized_to_it_and_one_over_the_device_limit_is_too_large() {
    let boxes = vec![[None, Some(rect(0, 0, 1500, 20)), None, None], [None, Some(rect(0, 0, 8, 8)), None, None]];
    let sheet = SheetLayout::pack(&boxes, 4096, 8 * MIB).unwrap();
    assert_eq!(sheet.pages.iter().map(|p| p.size).collect::<Vec<_>>(), [[1500, 20], [8, 8]]);
    let huge = vec![[None, Some(rect(0, 0, 5000, 20)), None, None]];
    assert_eq!(SheetLayout::pack(&huge, 4096, 8 * MIB), Err(UploadError::TooLarge));
}

#[test]
fn only_the_pages_with_an_emitting_cell_get_an_emission_page_and_it_costs_a_byte_a_pixel() {
    // two Base pages, one cell each: frame 0 (1500 x 20) does not emit, frame 1 (8 x 8) does
    let boxes = vec![[None, Some(rect(0, 0, 1500, 20)), None, None], [None, Some(rect(0, 0, 8, 8)), None, None]];
    let packed = SheetLayout::pack(&boxes, 4096, 8 * MIB).unwrap();
    let colour_bytes = packed.bytes();
    assert_eq!(colour_bytes, (1500 * 20 + 8 * 8) * 4);
    let sheet = packed.with_emission(&[[false; 4], [false, true, false, false]]);
    assert_eq!(sheet.pages.len(), 3);
    assert_eq!((sheet.emit_page(0), sheet.emit_page(1)), (None, Some(2)));
    assert_eq!(sheet.pages[2].format, PageFormat::R8);
    assert_eq!((sheet.pages[2].layer, sheet.pages[2].size), (Layer::Base, [8, 8]));
    assert_eq!(sheet.bytes(), colour_bytes + 8 * 8);
    // the cell on the emission page is the colour cell, so the frame's emission goes where its colour is
    let (colour, emit) = (sheet.cell(1, Layer::Base).unwrap(), sheet.emit_cell(1, Layer::Base).unwrap());
    assert_eq!((emit.page, emit.at, emit.rect), (2, colour.at, colour.rect));
    assert_eq!(sheet.emit_cell(0, Layer::Base), None);
    assert_eq!(sheet.cells_on(2).collect::<Vec<_>>(), sheet.cells_on(1).collect::<Vec<_>>());
}

#[test]
fn a_cell_emits_only_when_its_own_frame_does_though_it_shares_a_page_with_one_that_does() {
    let boxes = vec![[None, Some(rect(0, 0, 8, 8)), None, None], [None, Some(rect(0, 0, 8, 8)), None, None]];
    let sheet = SheetLayout::pack(&boxes, 4096, 8 * MIB).unwrap().with_emission(&[[false; 4], [false, true, false, false]]);
    assert_eq!(sheet.cell(0, Layer::Base).unwrap().page, sheet.cell(1, Layer::Base).unwrap().page);
    assert_eq!((sheet.emits(0, Layer::Base), sheet.emits(1, Layer::Base)), (false, true));
    assert!(!sheet.region(0, Layer::Base, TextureRef(3)).unwrap().emits);
    assert!(sheet.region(1, Layer::Base, TextureRef(3)).unwrap().emits);
    assert_eq!(sheet.region(0, Layer::Front, TextureRef(3)), None);
}
