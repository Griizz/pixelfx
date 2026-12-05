use pixelfx_baker::{PageLayout, UploadError, atlas_pages};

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
        assert!(p.frames == 1 || p.bytes(cell) <= max_bytes);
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
