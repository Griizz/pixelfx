//! What the preview shows and how a plane becomes pixels on screen. No window: the front end only hands the bytes to
//! GPUI.
//!
//! GPUI samples images with a linear filter and draws them in logical pixels, so a picture is only crisp when it is
//! scaled by an integer on the CPU, in *device* pixels, and shown at exactly that size ([`device_zoom`],
//! [`logical_size`]; the spike is recorded in the design, Question 8).

use crate::protocol::Plane;
use pixelfx::core::scene::BACKDROPS;

/// The largest zoom the preview offers.
pub const MAX_ZOOM: u32 = 32;
/// A checker cell, in device pixels: what a transparent pixel shows.
const CHECKER_CELL: usize = 8;
const CHECKER: [[u8; 3]; 2] = [[0x26, 0x26, 0x2b], [0x31, 0x31, 0x38]];

/// The backdrop names of the preview: the engine's, then `none` (the checker shows through).
pub fn backdrops() -> Vec<&'static str> {
    BACKDROPS.iter().copied().chain(std::iter::once("none")).collect()
}

/// The planes the view can show for an effect that drew on `layers`: the composite, then each of them in draw order,
/// then the emission of each colour layer among them.
pub fn planes_for(layers: &[String]) -> Vec<Plane> {
    std::iter::once(Plane::Composite).chain(Plane::ALL.into_iter().filter(|p| p.layer_name().is_some_and(|n| layers.iter().any(|l| l == n)))).collect()
}

/// Device pixels per art pixel for a zoom of `zoom` at window scale `scale`: the same whole number everywhere.
pub fn device_zoom(zoom: u32, scale: f32) -> usize {
    ((zoom as f32 * scale).round() as usize).max(1)
}

/// The size to draw a `w` by `h` picture upscaled by `device_zoom`, in logical pixels, so that it lands on whole device
/// pixels again.
pub fn logical_size(w: usize, h: usize, device_zoom: usize, scale: f32) -> (f32, f32) {
    ((w * device_zoom) as f32 / scale, (h * device_zoom) as f32 / scale)
}

/// The largest zoom (1..=[`MAX_ZOOM`]) at which a `w` by `h` picture fits `avail_w` by `avail_h` logical pixels.
pub fn fit_zoom(w: usize, h: usize, avail_w: f32, avail_h: f32, scale: f32) -> u32 {
    if w == 0 || h == 0 {
        return 1;
    }
    let fits = |z: u32| {
        let d = device_zoom(z, scale);
        let (lw, lh) = logical_size(w, h, d, scale);
        lw <= avail_w && lh <= avail_h
    };
    (1..=MAX_ZOOM).take_while(|&z| fits(z)).last().unwrap_or(1)
}

fn over_checker(px: &[u8], x: usize, y: usize) -> [u8; 3] {
    let a = u32::from(px[3]);
    if a == 255 {
        return [px[0], px[1], px[2]];
    }
    let back = CHECKER[((x / CHECKER_CELL) + (y / CHECKER_CELL)) % 2];
    let mix = |c: u8, b: u8| ((u32::from(c) * a + u32::from(b) * (255 - a) + 127) / 255) as u8;
    [mix(px[0], back[0]), mix(px[1], back[1]), mix(px[2], back[2])]
}

/// A straight-alpha RGBA picture, each pixel repeated `zoom` times in both directions (nearest, nothing else), the
/// alpha laid over the checker, as a binary PNM (`P6`): GPUI decodes it without compression.
pub fn upscale_pnm(rgba: &[u8], w: usize, h: usize, zoom: usize) -> Vec<u8> {
    assert_eq!(rgba.len(), w * h * 4, "an RGBA picture of {w}x{h}");
    let zoom = zoom.max(1);
    let (ow, oh) = (w * zoom, h * zoom);
    let head = format!("P6\n{ow} {oh}\n255\n");
    let mut out = Vec::with_capacity(head.len() + ow * oh * 3);
    out.extend_from_slice(head.as_bytes());
    for sy in 0..h {
        let row = &rgba[sy * w * 4..(sy + 1) * w * 4];
        let opaque = row.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
        let mut line = Vec::with_capacity(ow * 3);
        for dy in 0..zoom {
            // an opaque row is the same on every one of its `zoom` lines
            if dy == 0 || !opaque {
                line.clear();
                let y = sy * zoom + dy;
                for (sx, p) in row.as_chunks::<4>().0.iter().enumerate() {
                    if opaque {
                        for _ in 0..zoom {
                            line.extend_from_slice(&p[..3]);
                        }
                    } else {
                        for dx in 0..zoom {
                            line.extend_from_slice(&over_checker(p, sx * zoom + dx, y));
                        }
                    }
                }
            }
            out.extend_from_slice(&line);
        }
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let crc = crc32(&out[from..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// An 8-bit RGB PNG of `rgb` (`w * h * 3` bytes), unfiltered, deflated with `miniz_oxide`.
pub fn encode_png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    assert_eq!(rgb.len(), w * h * 3, "an RGB picture of {w}x{h}");
    let mut raw = Vec::with_capacity(h * (w * 3 + 1));
    for row in rgb.chunks(w.max(1) * 3).take(h) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The PNG of a binary PNM as `upscale_pnm` writes it: what GPUI is handed, as a file.
pub fn png_from_pnm(pnm: &[u8]) -> Option<Vec<u8>> {
    let mut lines = pnm.splitn(4, |&b| b == b'\n');
    (lines.next()? == b"P6").then_some(())?;
    let dims = std::str::from_utf8(lines.next()?).ok()?;
    let (w, h) = dims.split_once(' ')?;
    let (w, h): (usize, usize) = (w.parse().ok()?, h.parse().ok()?);
    (lines.next()? == b"255").then_some(())?;
    let body = lines.next()?;
    (body.len() == w * h * 3).then(|| encode_png(w, h, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(pnm: &[u8]) -> &[u8] {
        // "P6\nW H\n255\n": three newlines
        let mut n = 0;
        let at = pnm.iter().position(|&b| {
            if b == b'\n' {
                n += 1;
            }
            n == 3
        });
        &pnm[at.unwrap() + 1..]
    }

    #[test]
    fn every_pixel_becomes_a_solid_block_and_nothing_blends() {
        let rgba = [255, 0, 0, 255, 0, 0, 255, 255, 1, 2, 3, 255, 9, 9, 9, 255];
        let pnm = upscale_pnm(&rgba, 2, 2, 3);
        assert!(pnm.starts_with(b"P6\n6 6\n255\n"));
        let b = body(&pnm);
        assert_eq!(b.len(), 6 * 6 * 3);
        let at = |x: usize, y: usize| &b[(y * 6 + x) * 3..(y * 6 + x) * 3 + 3];
        for y in 0..6 {
            for x in 0..6 {
                let want: &[u8] = match (x / 3, y / 3) {
                    (0, 0) => &[255, 0, 0],
                    (1, 0) => &[0, 0, 255],
                    (0, 1) => &[1, 2, 3],
                    _ => &[9, 9, 9],
                };
                assert_eq!(at(x, y), want, "({x}, {y})");
            }
        }
    }

    #[test]
    fn transparency_shows_the_checker_and_partial_alpha_mixes_with_it() {
        let clear = upscale_pnm(&[200, 10, 10, 0], 1, 1, 16);
        let b = body(&clear);
        let at = |x: usize, y: usize| b[(y * 16 + x) * 3..(y * 16 + x) * 3 + 3].to_vec();
        assert_eq!(at(0, 0), CHECKER[0]);
        assert_eq!(at(8, 0), CHECKER[1]);
        assert_eq!(at(0, 8), CHECKER[1]);
        assert_eq!(at(8, 8), CHECKER[0]);
        // the colour of a fully transparent pixel never leaks
        assert!(!b.as_chunks::<3>().0.contains(&[200, 10, 10]));
        let half = over_checker(&[255, 255, 255, 128], 0, 0);
        assert!(half[0] > CHECKER[0][0] && half[0] < 255);
        assert_eq!(over_checker(&[1, 2, 3, 255], 5, 5), [1, 2, 3]);
    }

    #[test]
    fn the_png_of_a_zoomed_picture_decodes_to_the_same_pixels() {
        let rgba = [255, 0, 0, 255, 0, 0, 255, 255, 1, 2, 3, 255, 9, 9, 9, 255];
        let pnm = upscale_pnm(&rgba, 2, 2, 3);
        let png = png_from_pnm(&pnm).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // IHDR: length 13, then width and height
        assert_eq!((&png[12..16], u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap())), (&b"IHDR"[..], 6, 6));
        let idat = png.windows(4).position(|w| w == b"IDAT").unwrap();
        let len = u32::from_be_bytes(png[idat - 4..idat].try_into().unwrap()) as usize;
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&png[idat + 4..idat + 4 + len]).unwrap();
        let rows: Vec<u8> = raw.chunks(6 * 3 + 1).flat_map(|r| {
            assert_eq!(r[0], 0);
            r[1..].to_vec()
        }).collect();
        assert_eq!(rows, body(&pnm));
        // CRC of the IEND chunk is the well-known constant
        assert_eq!(&png[png.len() - 4..], &[0xae, 0x42, 0x60, 0x82]);
        assert_eq!(png_from_pnm(b"P5\n1 1\n255\nx"), None);
    }

    #[test]
    fn zoom_one_is_the_picture_itself() {
        let rgba = [1, 2, 3, 255, 4, 5, 6, 255];
        assert_eq!(body(&upscale_pnm(&rgba, 2, 1, 1)), [1, 2, 3, 4, 5, 6]);
        assert!(upscale_pnm(&rgba, 2, 1, 0).starts_with(b"P6\n2 1\n"));
    }

    #[test]
    fn the_device_size_is_whole_pixels_at_any_scale() {
        for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0] {
            for zoom in 1..=MAX_ZOOM {
                let d = device_zoom(zoom, scale);
                let (lw, lh) = logical_size(37, 21, d, scale);
                assert!(((lw * scale) - (37 * d) as f32).abs() < 1e-3 && ((lh * scale) - (21 * d) as f32).abs() < 1e-3);
            }
        }
        assert_eq!(device_zoom(3, 1.5), 5); // 4.5 rounds up, uniformly for the whole picture
        assert_eq!(device_zoom(1, 1.0), 1);
        assert_eq!(device_zoom(0, 1.0), 1);
    }

    #[test]
    fn fit_picks_the_largest_zoom_that_fits() {
        assert_eq!(fit_zoom(100, 50, 640.0, 480.0, 1.0), 6);
        assert_eq!(fit_zoom(100, 50, 99.0, 99.0, 1.0), 1);
        assert_eq!(fit_zoom(1, 1, 1e6, 1e6, 1.0), MAX_ZOOM);
        assert_eq!(fit_zoom(0, 0, 100.0, 100.0, 1.0), 1);
        // at 2x scale a zoom of 3 is 6 device pixels, 3 logical per art pixel
        assert_eq!(fit_zoom(100, 100, 300.0, 300.0, 2.0), 3);
    }

    #[test]
    fn the_views_of_an_effect_are_the_composite_and_its_layers_in_draw_order() {
        let layers = ["light".to_string(), "base".to_string()];
        assert_eq!(planes_for(&layers), [Plane::Composite, Plane::Base, Plane::Light, Plane::EmitBase]);
        assert_eq!(planes_for(&[]), [Plane::Composite]);
        let colours = ["front".to_string(), "back".to_string()];
        assert_eq!(planes_for(&colours), [Plane::Composite, Plane::Back, Plane::Front, Plane::EmitBack, Plane::EmitFront]);
        assert_eq!(backdrops().last(), Some(&"none"));
        assert_eq!(backdrops().len(), BACKDROPS.len() + 1);
    }
}
