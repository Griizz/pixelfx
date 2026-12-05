//! A small PNG writer (port of tools/lib/png.mjs): RGBA, 8 bits per channel, the Sub filter on every row, one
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
    let stride = w * 4;
    let mut raw = vec![0u8; (stride + 1) * h];
    for y in 0..h {
        let o = y * (stride + 1);
        raw[o] = 1; // Sub filter: pixel art has long runs, so differences compress well
        let row = &rgba[y * stride..(y + 1) * stride];
        for x in 0..stride {
            raw[o + 1 + x] = row[x].wrapping_sub(if x >= 4 { row[x - 4] } else { 0 });
        }
    }
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 10);
    let table = crc_table();
    let mut out = Vec::with_capacity(idat.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    chunk(&mut out, &table, b"IHDR", &ihdr);
    chunk(&mut out, &table, b"IDAT", &idat);
    chunk(&mut out, &table, b"IEND", &[]);
    out
}
