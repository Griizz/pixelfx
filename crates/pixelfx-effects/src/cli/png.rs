//! A small PNG writer (port of tools/lib/png.mjs): RGBA or grey, 8 bits per channel, the Sub filter on every row, one
//! IDAT chunk deflated at the highest level.

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (n, slot) in t.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    t
}

fn chunk(out: &mut Vec<u8>, table: &[u32; 256], ty: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(ty);
    out.extend_from_slice(data);
    let mut c = !0u32;
    for &b in &out[start..] {
        c = table[((c ^ b as u32) & 255) as usize] ^ (c >> 8);
    }
    out.extend_from_slice(&(!c).to_be_bytes());
}

/// Encode w x h RGBA bytes as a PNG.
pub fn encode_png(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    encode(w, h, rgba, 4, 6)
}

/// Encode w x h grey bytes (one per pixel) as an 8-bit greyscale PNG.
pub fn encode_png_gray(w: usize, h: usize, grey: &[u8]) -> Vec<u8> {
    encode(w, h, grey, 1, 0)
}

/// `bpp` bytes per pixel, PNG colour type `ctype`.
fn encode(w: usize, h: usize, px: &[u8], bpp: usize, ctype: u8) -> Vec<u8> {
    let stride = w * bpp;
    let mut raw = vec![0u8; (stride + 1) * h];
    for y in 0..h {
        let o = y * (stride + 1);
        raw[o] = 1; // Sub filter: pixel art has long runs, so differences compress well
        let row = &px[y * stride..(y + 1) * stride];
        for x in 0..stride {
            raw[o + 1 + x] = row[x].wrapping_sub(if x >= bpp { row[x - bpp] } else { 0 });
        }
    }
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = ctype;
    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 10);
    let table = crc_table();
    let mut out = Vec::with_capacity(idat.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    chunk(&mut out, &table, b"IHDR", &ihdr);
    chunk(&mut out, &table, b"IDAT", &idat);
    chunk(&mut out, &table, b"IEND", &[]);
    out
}

/// Decode an 8-bit RGBA or greyscale, non-interlaced PNG (any row filter) into (width, height, RGBA bytes). A grey
/// pixel `v` becomes `[v, v, v, 255]` for `v > 0`, and transparent black for 0: in an emission sheet the pixels that
/// emit are the ones drawn.
pub fn decode_png(buf: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    if buf.len() < 8 || buf[..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err("not a png".into());
    }
    let (mut i, mut w, mut h, mut bpp, mut idat) = (8, 0usize, 0usize, 4usize, vec![]);
    while i + 8 <= buf.len() {
        let len = u32::from_be_bytes(buf[i..i + 4].try_into().unwrap()) as usize;
        let ty = &buf[i + 4..i + 8];
        let data = buf.get(i + 8..i + 8 + len).ok_or("truncated chunk")?;
        match ty {
            b"IHDR" => {
                if data.len() < 13 {
                    return Err("short IHDR".into());
                }
                w = u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize;
                h = u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize;
                if data[8] != 8 || !matches!(data[9], 0 | 6) || data[12] != 0 {
                    return Err("only 8-bit RGBA or grey, non-interlaced".into());
                }
                bpp = if data[9] == 0 { 1 } else { 4 };
            }
            b"IDAT" => idat.extend_from_slice(data),
            _ => {}
        }
        i += 12 + len;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).map_err(|e| format!("inflate: {e:?}"))?;
    let stride = w * bpp;
    if raw.len() != (stride + 1) * h {
        return Err("bad data length".into());
    }
    let mut out = vec![0u8; stride * h];
    for y in 0..h {
        let f = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= bpp { out[y * stride + x - bpp] as i32 } else { 0 };
            let b = if y > 0 { out[(y - 1) * stride + x] as i32 } else { 0 };
            let c = if x >= bpp && y > 0 { out[(y - 1) * stride + x - bpp] as i32 } else { 0 };
            let pred = match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => return Err(format!("filter {f}")),
            };
            out[y * stride + x] = (line[x] as i32 + pred) as u8;
        }
    }
    if bpp == 1 {
        out = out.iter().flat_map(|&v| [v, v, v, if v > 0 { 255 } else { 0 }]).collect();
    }
    Ok((w, h, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grey_png_decodes_to_the_pixels_that_emit() {
        let grey: Vec<u8> = (0..12u8).map(|i| if i % 3 == 0 { 0 } else { i * 20 }).collect();
        let (w, h, rgba) = decode_png(&encode_png_gray(4, 3, &grey)).unwrap();
        assert_eq!((w, h), (4, 3));
        for (i, &v) in grey.iter().enumerate() {
            assert_eq!(rgba[i * 4..i * 4 + 4], [v, v, v, if v > 0 { 255 } else { 0 }]);
        }
    }
}
