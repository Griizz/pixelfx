//! Engine-free geometry and bookkeeping shared by both uploaders: where a frame sits in a grid of cells, and the
//! free-after-rebind queue.

use pixelfx::core::math::Rect;
use pixelfx_baker::{PageLayout, UploadError, atlas_pages};

/// Cell `index` of a row-major grid of `cols` columns of cells of `cell` = `[w, h]`.
pub(crate) fn cell_rect(index: usize, cols: u32, cell: [u32; 2]) -> Rect {
    let cols = cols as usize;
    Rect {
        x: ((index % cols) * cell[0] as usize) as i32,
        y: ((index / cols) * cell[1] as usize) as i32,
        w: cell[0] as i32,
        h: cell[1] as i32,
    }
}

/// The part `crop` (in frame coordinates) of a frame stored at `cell`.
pub(crate) fn cropped(cell: Rect, crop: Rect) -> Rect {
    Rect { x: cell.x + crop.x, y: cell.y + crop.y, w: crop.w, h: crop.h }
}

/// The grid in which one texture of at most `max_texture_size` per side holds all `frames` cells of `size`, with the
/// columns `atlas_pages` gives; `None` when there is nothing to hold, `TooLarge` when they do not fit one texture.
pub(crate) fn canvas_grid(frames: usize, size: [u32; 2], max_texture_size: u32) -> Result<Option<PageLayout>, UploadError> {
    match atlas_pages(frames, size, max_texture_size, usize::MAX)?.as_slice() {
        [] => Ok(None),
        [grid] => Ok(Some(*grid)),
        _ => Err(UploadError::TooLarge),
    }
}

/// Textures `region` no longer returns, held until no canvas item can still point at them: each is freed in the
/// `flush` of the game frame after the last one whose drawing could have used it.
///
/// A game frame runs the baker's calls, then `flush`, then drawing (`region`), then eviction (`free`). The queue counts
/// flushes, so it cannot tell whether a call between two flushes came before or after that frame's drawing; it assumes
/// after, which is exact for calls before the flush too (the drawing of the frame before may have used the texture).
#[derive(Debug)]
pub(crate) struct Retired<T> {
    flushes: u64,
    waiting: Vec<(u64, T)>,
}

impl<T> Default for Retired<T> {
    fn default() -> Self {
        Retired { flushes: 0, waiting: Vec::new() }
    }
}

impl<T> Retired<T> {
    /// Outside `flush`: `region` stops returning `item` now; freed two flushes on.
    pub fn retire(&mut self, item: T) {
        self.waiting.push((self.flushes + 2, item));
    }

    /// Inside `flush`, after [`due`](Self::due): `region` stops returning `item` from this game frame's drawing on; freed
    /// by the next flush.
    pub fn rebound(&mut self, item: T) {
        self.waiting.push((self.flushes + 1, item));
    }

    /// Starts a flush: the items to free in it.
    pub fn due(&mut self) -> Vec<T> {
        self.flushes += 1;
        let flushes = self.flushes;
        self.waiting.extract_if(.., |(at, _)| *at <= flushes).map(|(_, item)| item).collect()
    }

    /// Every waiting item, for shutdown.
    pub fn drain(&mut self) -> impl Iterator<Item = T> + '_ {
        self.waiting.drain(..).map(|(_, item)| item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn cells_run_row_major() {
        assert_eq!(cell_rect(0, 3, [10, 20]), rect(0, 0, 10, 20));
        assert_eq!(cell_rect(2, 3, [10, 20]), rect(20, 0, 10, 20));
        assert_eq!(cell_rect(4, 3, [10, 20]), rect(10, 20, 10, 20));
    }

    #[test]
    fn a_crop_offsets_inside_its_cell() {
        assert_eq!(cropped(rect(100, 40, 64, 64), rect(8, 4, 30, 20)), rect(108, 44, 30, 20));
    }

    #[test]
    fn the_canvas_is_one_texture() {
        let grid = canvas_grid(20, [100, 100], 1000).unwrap().unwrap();
        assert_eq!((grid.frames, grid.cols, grid.rows), (20, 10, 2));
        assert_eq!(grid.size([100, 100]), [1000, 200]);
    }

    #[test]
    fn a_canvas_too_large_for_one_texture_is_refused() {
        assert_eq!(canvas_grid(101, [100, 100], 1000), Err(UploadError::TooLarge));
        assert_eq!(canvas_grid(1, [1001, 10], 1000), Err(UploadError::TooLarge));
    }

    #[test]
    fn an_empty_plan_has_no_canvas() {
        assert_eq!(canvas_grid(0, [10, 10], 1000), Ok(None));
        assert_eq!(canvas_grid(5, [0, 10], 1000), Ok(None));
    }

    #[test]
    fn retired_before_a_flush_is_freed_by_the_next_but_one() {
        let mut r = Retired::default();
        r.due(); // flush 1; drawing 1 may use "a"
        r.retire("a"); // in game frame 2, before its flush: drawing 2 no longer uses it
        assert!(r.due().is_empty()); // flush 2
        assert_eq!(r.due(), ["a"]); // flush 3
    }

    #[test]
    fn retired_after_drawing_waits_a_whole_game_frame() {
        let mut r = Retired::default();
        r.due(); // flush 1, then drawing 1 used "a", then eviction retires it
        r.retire("a");
        assert!(r.due().is_empty()); // flush 2: drawing 2 is the first without it
        assert_eq!(r.due(), ["a"]); // flush 3
    }

    #[test]
    fn rebound_inside_a_flush_is_freed_by_the_next() {
        let mut r = Retired::default();
        r.due(); // flush 1: drawing 1 still used the old texture
        assert!(r.due().is_empty()); // flush 2 binds the replacement: drawing 2 uses it
        r.rebound("old");
        assert_eq!(r.due(), ["old"]); // flush 3
        assert!(r.due().is_empty());
    }

    #[test]
    fn drain_returns_everything_waiting() {
        let mut r = Retired::default();
        r.retire(1);
        r.rebound(2);
        assert_eq!(r.drain().collect::<Vec<_>>(), [1, 2]);
        assert!(r.due().is_empty());
    }
}
