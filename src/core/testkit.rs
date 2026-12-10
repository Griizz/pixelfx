//! Helpers shared by the core's unit tests: small frames read back as text.

use super::fx::Frame;
use super::painter::Layer;

/// A layer of `f` as rows of `#` (pixel set) and `.` (zero), joined by newlines: what an assert compares a shape
/// against. Back and Front of a frame that isn't split come out empty.
pub fn art(f: &Frame, l: Layer) -> String {
    let px = f.pixels(l);
    if px.is_empty() {
        return String::new();
    }
    px.chunks(f.w).map(|row| row.iter().map(|&p| if p == 0 { '.' } else { '#' }).collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// The layers of `f` that hold a non-zero pixel, in `Layer::ALL` order.
pub fn drawn(f: &Frame) -> Vec<Layer> {
    Layer::ALL.into_iter().filter(|&l| f.pixels(l).iter().any(|&p| p != 0)).collect()
}
