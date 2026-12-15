//! Emission on the Godot side: the `R8` emission texture of a colour texture is bound to it as a `CanvasTexture`'s
//! specular channel, so a canvas item that draws the colour texture reads the emission at the same UV
//! (`SPECULAR_SHININESS_TEXTURE` in the layer shader, see `draw`). A colour texture without emission is drawn as it is:
//! the shader finds Godot's default shininess (1, where an emission texture's `CanvasTexture` has 0) and adds nothing.
//!
//! Both uploaders make their `CanvasTexture`s through [`Server`], the one seam between their rules and Godot's
//! RenderingServer, so those rules are tested without a Godot runtime.

use godot::builtin::{Color, PackedByteArray, Rid};
use godot::classes::image::Format;
use godot::classes::rendering_server::{CanvasItemTextureFilter, CanvasTextureChannel};
use godot::classes::{Image, RenderingServer};
use godot::obj::Singleton;
use pixelfx_baker::PageFormat;

/// The RenderingServer calls the uploaders make on the main thread.
pub trait Server {
    /// A 2D texture of `w`×`h` from `bytes` in `format` (the RenderingServer route's frames and pages); `None` if
    /// Godot refused it (it logs why).
    fn texture(&mut self, w: u32, h: u32, format: PageFormat, bytes: &[u8]) -> Option<Rid>;
    /// A `CanvasTexture` drawing `colour` with `emit` as its specular channel, sampled nearest.
    fn canvas_texture(&mut self, colour: Rid, emit: Rid) -> Rid;
    /// Frees any RID this server made.
    fn free(&mut self, rid: Rid);
}

/// Godot's RenderingServer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Godot;

impl Server for Godot {
    fn texture(&mut self, w: u32, h: u32, format: PageFormat, bytes: &[u8]) -> Option<Rid> {
        let format = match format {
            PageFormat::Rgba8 => Format::RGBA8,
            PageFormat::R8 => Format::R8,
        };
        let image = Image::create_from_data(w as i32, h as i32, false, format, &PackedByteArray::from(bytes))?;
        let rid = RenderingServer::singleton().texture_2d_create(&image);
        rid.is_valid().then_some(rid)
    }

    fn canvas_texture(&mut self, colour: Rid, emit: Rid) -> Rid {
        let mut rs = RenderingServer::singleton();
        let ct = rs.canvas_texture_create();
        rs.canvas_texture_set_channel(ct, CanvasTextureChannel::DIFFUSE, colour);
        rs.canvas_texture_set_channel(ct, CanvasTextureChannel::SPECULAR, emit);
        // Shininess 0 marks the CanvasTexture as one with emission: the shader cannot tell an emission texture from
        // Godot's default white specular texture by its colour, which `texture_rd_create` swizzles an `R8` into.
        // The specular colour is black so no Godot lighting path could ever read the texture as a highlight.
        rs.canvas_texture_set_shading_parameters(ct, Color::BLACK, 0.0);
        rs.canvas_texture_set_texture_filter(ct, CanvasItemTextureFilter::NEAREST);
        ct
    }

    fn free(&mut self, rid: Rid) {
        RenderingServer::singleton().free_rid(rid);
    }
}

/// A stand-in for the RenderingServer that records what the uploaders make and free.
#[cfg(test)]
pub(crate) mod fake {
    use std::collections::HashMap;

    use super::*;

    /// A texture a test server made.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Made {
        pub format: PageFormat,
        pub size: [u32; 2],
    }

    #[derive(Default)]
    pub struct Fake {
        next: u64,
        /// Live textures made through `texture`.
        pub textures: HashMap<u64, Made>,
        /// Live canvas textures: its RID and the `(colour, emission)` it was made over.
        pub canvases: HashMap<u64, (Rid, Rid)>,
        /// Refuse the next texture the server is asked for.
        pub refuse: bool,
    }

    impl Fake {
        /// How many live textures there are in `format`.
        pub fn live(&self, format: PageFormat) -> usize {
            self.textures.values().filter(|t| t.format == format).count()
        }

        /// The bytes of the live textures in `format`.
        pub fn bytes(&self, format: PageFormat) -> usize {
            self.textures.values().filter(|t| t.format == format).map(|t| t.size[0] as usize * t.size[1] as usize * format.bytes_per_pixel()).sum()
        }
    }

    impl Server for Fake {
        fn texture(&mut self, w: u32, h: u32, format: PageFormat, bytes: &[u8]) -> Option<Rid> {
            assert_eq!(bytes.len(), w as usize * h as usize * format.bytes_per_pixel(), "a texture holds exactly its pixels");
            if std::mem::take(&mut self.refuse) {
                return None;
            }
            self.next += 1;
            self.textures.insert(self.next, Made { format, size: [w, h] });
            Some(Rid::new(self.next))
        }

        fn canvas_texture(&mut self, colour: Rid, emit: Rid) -> Rid {
            self.next += 1;
            self.canvases.insert(self.next, (colour, emit));
            Rid::new(self.next)
        }

        fn free(&mut self, rid: Rid) {
            let id = rid.to_u64();
            let gone = self.textures.remove(&id).is_some() || self.canvases.remove(&id).is_some();
            assert!(gone, "{rid:?} freed once and made by this server");
        }
    }
}
