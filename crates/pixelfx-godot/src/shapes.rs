//! Actor shapes: the game's own body silhouettes, which effects that need an actor paint around.
//!
//! The server keeps no shape table. A shape lives as long as the game or some look holds its [`Shape`], so there is
//! no lock and nothing to unregister. Looks hash a shape by its id only.

use std::sync::Arc;

use pixelfx::core::Mask;
use pixelfx::{Actor, Anchors, ShapeId};
use pixelfx_baker::Shape;

/// Why `attach` refused an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachError {
    /// The effect paints around an actor (`meta.actor != 0`) and was attached without a shape. No bake started.
    NeedsShape,
}

impl std::fmt::Display for AttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttachError::NeedsShape => write!(f, "the effect paints around an actor and was attached without a shape"),
        }
    }
}

impl std::error::Error for AttachError {}

/// Hands out shape ids, one per registered shape, for the life of one server.
#[derive(Debug, Default)]
pub(crate) struct Shapes {
    next: u32,
}

impl Shapes {
    /// See [`register_shape`].
    pub fn register(&mut self, mask: &[u8], size: [u32; 2], pivot: [f32; 2], anchors: Option<Anchors>) -> Shape {
        let id = ShapeId(self.next);
        self.next += 1;
        register_shape(id, mask, size, pivot, anchors)
    }
}

/// A shape `id` from a mask of `size` = `[w, h]` pixels: one byte per pixel, row-major, top row first; any non-zero
/// byte is body. So both a 0/1 mask and a sprite's alpha channel work (with alpha, every pixel that is not fully
/// transparent counts). `pivot` is the feet point in mask pixels (pixelfx's stock actors use `[floor(w / 2), h]`).
/// Without `anchors` they are derived with the stock 1× proportions (`Actor::from_mask`).
///
/// Panics if `mask` does not hold exactly `w * h` bytes.
pub(crate) fn register_shape(id: ShapeId, mask: &[u8], size: [u32; 2], pivot: [f32; 2], anchors: Option<Anchors>) -> Shape {
    let [w, h] = size.map(|n| n as usize);
    assert_eq!(mask.len(), w * h, "register_shape: a {w} x {h} mask needs {} bytes, got {}", w * h, mask.len());
    let mask = Mask { w, h, data: mask.to_vec() };
    let actor = Actor::from_mask(mask, pivot.map(f64::from), anchors);
    Shape { id, actor: Arc::new(actor) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_get_the_next_id_and_keep_their_mask() {
        let mut shapes = Shapes::default();
        let a = shapes.register(&[0, 255, 1, 0, 0, 0], [3, 2], [1.0, 2.0], None);
        let b = shapes.register(&[1], [1, 1], [0.0, 1.0], None);
        assert_eq!((a.id, b.id), (ShapeId(0), ShapeId(1)));
        assert_eq!((a.actor.mask.w, a.actor.mask.h), (3, 2));
        assert_eq!(a.actor.mask.data, [0, 255, 1, 0, 0, 0]);
        assert_eq!([a.actor.x, a.actor.y], [-1.0, -2.0]);
    }

    #[test]
    #[should_panic(expected = "needs 6 bytes")]
    fn a_mask_of_the_wrong_length_panics() {
        Shapes::default().register(&[1; 5], [3, 2], [0.0, 0.0], None);
    }
}
