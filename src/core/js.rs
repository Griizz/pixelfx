//! JavaScript (V8 / Node) number semantics: Math functions, ToInt32/ToUint32,
//! Number formatting and an insertion-ordered JSON value with `JSON.stringify` output.
//!
//! The Math functions reproduce the reference Node (26, V8 14.6, x86-64-v3 build) bit for bit:
//! sin/cos/tan/asin/acos/atan/atan2/exp/log/log2/cbrt are V8's fdlibm ports
//! (`src/base/ieee754.cc`) as that build compiled them, i.e. with the multiply-adds the
//! compiler fused (each one is an explicit [`fma`] here); `pow` is V8's `math::pow` in front
//! of glibc's `pow` (FMA build); `hypot` is V8's Torque `MathHypot`.

// ---------------------------------------------------------------------------
// Math
// ---------------------------------------------------------------------------

/// `a * b + c` with one rounding: a multiply-add the reference build fused.
#[inline(always)]
fn fma(a: f64, b: f64, c: f64) -> f64 {
    a.mul_add(b, c)
}

#[inline(always)]
const fn fb(bits: u64) -> f64 {
    f64::from_bits(bits)
}

/// High 32 bits of `x` (fdlibm GET_HIGH_WORD).
#[inline(always)]
fn high(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

/// Low 32 bits of `x` (fdlibm GET_LOW_WORD).
#[inline(always)]
fn low(x: f64) -> u32 {
    x.to_bits() as u32
}

#[inline(always)]
fn from_words(hi: u32, lo: u32) -> f64 {
    f64::from_bits(((hi as u64) << 32) | lo as u64)
}

/// `x` with its low 32 bits cleared (fdlibm SET_LOW_WORD(x, 0)).
#[inline(always)]
fn clear_low(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_0000_0000)
}

/// x * 2^n, exact unless the result over/underflows.
fn scalbn(x: f64, mut n: i32) -> f64 {
    let mut y = x;
    if n > 1023 {
        y *= fb(0x7fe0_0000_0000_0000);
        n -= 1023;
        if n > 1023 {
            y *= fb(0x7fe0_0000_0000_0000);
            n = (n - 1023).min(1023);
        }
    } else if n < -1022 {
        // 2^-1022 * 2^53 keeps the intermediate normal.
        y *= fb(0x0360_0000_0000_0000);
        n += 1022 - 53;
        if n < -1022 {
            y *= fb(0x0360_0000_0000_0000);
            n = (n + 1022 - 53).max(-1022);
        }
    }
    y * fb(((0x3ff + n) as u64) << 52)
}

const ONE_BITS: u64 = 0x3ff0_0000_0000_0000;

/// `Math.sin`.
pub fn sin(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return k_sin0(x);
    }
    if ix >= 0x7ff0_0000 {
        // `x - x`: NaN for Inf/NaN input, as in fdlibm.
        #[allow(clippy::eq_op)]
        return x - x;
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => k_sin(y0, y1),
        1 => k_cos(y0, y1),
        2 => -k_sin(y0, y1),
        _ => -k_cos(y0, y1),
    }
}

/// `Math.cos`.
pub fn cos(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return k_cos(x, 0.0);
    }
    if ix >= 0x7ff0_0000 {
        // `x - x`: NaN for Inf/NaN input, as in fdlibm.
        #[allow(clippy::eq_op)]
        return x - x;
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => k_cos(y0, y1),
        1 => -k_sin(y0, y1),
        2 => -k_cos(y0, y1),
        _ => k_sin(y0, y1),
    }
}

/// `Math.tan`.
pub fn tan(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return k_tan(x, 0.0, 1);
    }
    if ix >= 0x7ff0_0000 {
        // `x - x`: NaN for Inf/NaN input, as in fdlibm.
        #[allow(clippy::eq_op)]
        return x - x;
    }
    let (n, y0, y1) = rem_pio2(x);
    k_tan(y0, y1, 1 - ((n & 1) << 1))
}

const S1: f64 = fb(0xbfc5_5555_5555_5549);
const S2: f64 = fb(0x3f81_1111_1110_f8a6);
const S3: f64 = fb(0xbf2a_01a0_19c1_61d5);
const S4: f64 = fb(0x3ec7_1de3_57b1_fe7d);
const S5: f64 = fb(0xbe5a_e5e6_8a2b_9ceb);
const S6: f64 = fb(0x3de5_d93a_5acf_d57c);

/// fdlibm __kernel_sin(x, 0, 0) on [-pi/4, pi/4].
fn k_sin0(x: f64) -> f64 {
    if high(x) & 0x7fff_ffff < 0x3e40_0000 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = fma(z, fma(z, fma(z, fma(z, S6, S5), S4), S3), S2);
    fma(v, fma(z, r, S1), x)
}

/// fdlibm __kernel_sin(x, y, 1): sin(x + y), y the tail of x.
fn k_sin(x: f64, y: f64) -> f64 {
    if high(x) & 0x7fff_ffff < 0x3e40_0000 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = fma(z, fma(z, fma(z, fma(z, S6, S5), S4), S3), S2);
    x - fma(v, -S1, fma(z, fma(0.5, y, -(v * r)), -y))
}

/// fdlibm __kernel_cos(x, y): cos(x + y) on [-pi/4, pi/4].
fn k_cos(x: f64, y: f64) -> f64 {
    const C1: f64 = fb(0x3fa5_5555_5555_554c);
    const C2: f64 = fb(0xbf56_c16c_16c1_5177);
    const C3: f64 = fb(0x3efa_01a0_19cb_1590);
    const C4: f64 = fb(0xbe92_7e4f_809c_52ad);
    const C5: f64 = fb(0x3e21_ee9e_bdb4_b1c4);
    const C6: f64 = fb(0xbda8_fae9_be88_38d4);
    let ix = high(x) & 0x7fff_ffff;
    if ix < 0x3e40_0000 {
        return 1.0;
    }
    let z = x * x;
    let r = fma(z, fma(z, fma(z, fma(z, fma(z, C6, C5), C4), C3), C2), C1) * z;
    let hz = 0.5 * z;
    let d = fma(z, r, -(x * y));
    if ix < 0x3fd3_3333 {
        return 1.0 - (hz - d);
    }
    let qx = if ix > 0x3fe9_0000 { 0.28125 } else { from_words((ix - 0x0020_0000) as u32, 0) };
    (1.0 - qx) - ((hz - qx) - d)
}

/// fdlibm __kernel_tan(x, y, iy): tan(x + y) for iy = 1, -1/tan(x + y) for iy = -1.
fn k_tan(mut x: f64, mut y: f64, iy: i32) -> f64 {
    const T: [f64; 13] = [
        fb(0x3fd5_5555_5555_5563),
        fb(0x3fc1_1111_1110_fe7a),
        fb(0x3fab_a1ba_1bb3_41fe),
        fb(0x3f96_64f4_8406_d637),
        fb(0x3f82_26e3_e96e_8493),
        fb(0x3f6d_6d22_c956_0328),
        fb(0x3f57_dbc8_fee0_8315),
        fb(0x3f43_44d8_f2f2_6501),
        fb(0x3f30_26f7_1a8d_1068),
        fb(0x3f14_7e88_a037_92a6),
        fb(0x3f12_b80f_32f0_a7e9),
        fb(0xbef3_75cb_db60_5373),
        fb(0x3efb_2a70_74bf_7ad4),
    ];
    const PIO4: f64 = fb(0x3fe9_21fb_5444_2d18);
    const PIO4LO: f64 = fb(0x3c81_a626_3314_5c07);
    let hx = high(x);
    let ix = hx & 0x7fff_ffff;
    if ix < 0x3e30_0000 {
        if (ix as u32 | low(x) | (iy + 1) as u32) == 0 {
            return 1.0 / x.abs();
        }
        if iy == 1 {
            return x;
        }
        // -1 / (x + y), carefully.
        let w = x + y;
        let z = clear_low(w);
        let v = y - (z - x);
        let a = -1.0 / w;
        let t = clear_low(a);
        let s = fma(t, z, 1.0);
        return fma(a, fma(t, v, s), t);
    }
    let big = ix >= 0x3fe5_9428;
    if big {
        if hx < 0 {
            x = -x;
            y = -y;
        }
        x = (PIO4 - x) + (PIO4LO - y);
        y = 0.0;
    }
    let z = x * x;
    let w = z * z;
    let r = fma(w, fma(w, fma(w, fma(w, fma(w, T[11], T[9]), T[7]), T[5]), T[3]), T[1]);
    let v = fma(w, fma(w, fma(w, fma(w, fma(w, T[12], T[10]), T[8]), T[6]), T[4]), T[2]);
    let s = z * x;
    let r = fma(z, fma(s, fma(z, v, r), y), y);
    let r = fma(s, T[0], r);
    let w = x + r;
    if big {
        let v = iy as f64;
        return (1 - ((hx >> 30) & 2)) as f64 * (v - 2.0 * (x - (w * w / (w + v) - r)));
    }
    if iy == 1 {
        return w;
    }
    // -1 / (x + r), carefully.
    let z = clear_low(w);
    let v = r - (z - x);
    let a = -1.0 / w;
    let t = clear_low(a);
    let s = fma(t, z, 1.0);
    fma(a, fma(t, v, s), t)
}

/// fdlibm __ieee754_rem_pio2: (n, y0, y1) with x - n*pi/2 = y0 + y1, |y0 + y1| <= pi/4.
fn rem_pio2(x: f64) -> (i32, f64, f64) {
    const NPIO2_HW: [i32; 32] = [
        0x3ff921fb, 0x400921fb, 0x4012d97c, 0x401921fb, 0x401f6a7a, 0x4022d97c, 0x4025fdbb,
        0x402921fb, 0x402c463a, 0x402f6a7a, 0x4031475c, 0x4032d97c, 0x40346b9c, 0x4035fdbb,
        0x40378fdb, 0x403921fb, 0x403ab41b, 0x403c463a, 0x403dd85a, 0x403f6a7a, 0x40407e4c,
        0x4041475c, 0x4042106c, 0x4042d97c, 0x4043a28c, 0x40446b9c, 0x404534ac, 0x4045fdbb,
        0x4046c6cb, 0x40478fdb, 0x404858eb, 0x404921fb,
    ];
    const INVPIO2: f64 = fb(0x3fe4_5f30_6dc9_c883);
    const PIO2_1: f64 = fb(0x3ff9_21fb_5440_0000);
    const PIO2_1T: f64 = fb(0x3dd0_b461_1a62_6331);
    const PIO2_2: f64 = fb(0x3dd0_b461_1a60_0000);
    const PIO2_2T: f64 = fb(0x3ba3_198a_2e03_7073);
    const PIO2_3: f64 = fb(0x3ba3_198a_2e00_0000);
    const PIO2_3T: f64 = fb(0x397b_839a_2520_49c1);
    const TWO24: f64 = 16777216.0;

    let hx = high(x);
    let ix = hx & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return (0, x, 0.0);
    }
    if ix < 0x4002_d97c {
        // |x| < 3pi/4: n = +-1; near pi/2 use 33+33+53 bits of pi/2.
        let near = ix == 0x3ff9_21fb;
        let pt = if near { PIO2_2T } else { PIO2_1T };
        return if hx > 0 {
            let mut z = x - PIO2_1;
            if near {
                z -= PIO2_2;
            }
            let y0 = z - pt;
            (1, y0, (z - y0) - pt)
        } else {
            let mut z = x + PIO2_1;
            if near {
                z += PIO2_2;
            }
            let y0 = z + pt;
            (-1, y0, (z - y0) + pt)
        };
    }
    if ix <= 0x4139_21fb {
        // Medium size: |x| <~ 2^19 * pi/2.
        let t = x.abs();
        let n = fma(t, INVPIO2, 0.5) as i32;
        let fnn = n as f64;
        let mut r = fma(-fnn, PIO2_1, t);
        let mut w = fnn * PIO2_1T;
        let mut y0 = r - w;
        if !(n < 32 && ix != NPIO2_HW[(n - 1) as usize]) {
            let j = ix >> 20;
            if j - ((high(y0) >> 20) & 0x7ff) > 16 {
                // 2nd iteration, good to 118 bits.
                let t = r;
                r = fma(-fnn, PIO2_2, t);
                w = fma(fnn, PIO2_2T, -fma(-fnn, PIO2_2, t - r));
                y0 = r - w;
                if j - ((high(y0) >> 20) & 0x7ff) > 49 {
                    // 3rd iteration, 151 bits.
                    let t = r;
                    r = fma(-fnn, PIO2_3, t);
                    w = fma(fnn, PIO2_3T, -fma(-fnn, PIO2_3, t - r));
                    y0 = r - w;
                }
            }
        }
        let y1 = (r - y0) - w;
        return if hx < 0 { (-n, -y0, -y1) } else { (n, y0, y1) };
    }
    if ix >= 0x7ff0_0000 {
        // `x - x`: NaN for Inf/NaN input, as in fdlibm.
        #[allow(clippy::eq_op)]
        let v = x - x;
        return (0, v, v);
    }
    // Large: split |x| * 2^-e0 into three 24-bit pieces.
    let e0 = (ix >> 20) - 1046;
    let mut z = from_words((ix - (e0 << 20)) as u32, low(x));
    let mut tx = [0.0f64; 3];
    for t in tx.iter_mut().take(2) {
        *t = (z as i32) as f64;
        z = (z - *t) * TWO24;
    }
    tx[2] = z;
    let mut nx = 3;
    while tx[nx - 1] == 0.0 {
        nx -= 1;
    }
    let (n, y0, y1) = kernel_rem_pio2(&tx[..nx], e0);
    if hx < 0 {
        (-n, -y0, -y1)
    } else {
        (n, y0, y1)
    }
}

/// fdlibm __kernel_rem_pio2 with prec = 2 (all products are exact, so no fusion matters).
fn kernel_rem_pio2(x: &[f64], e0: i32) -> (i32, f64, f64) {
    const IPIO2: [i32; 66] = [
        0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163,
        0xABDEBB, 0xC561B7, 0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129,
        0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C, 0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C,
        0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11, 0x8B5A0A, 0x6D1F6D, 0x367ECF,
        0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7, 0x8A5292,
        0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3,
        0x91615E, 0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA,
        0x73A8C9, 0x60E27B, 0xC08C6B,
    ];
    const PIO2: [f64; 8] = [
        fb(0x3ff9_21fb_4000_0000),
        fb(0x3e74_442d_0000_0000),
        fb(0x3cf8_4698_8000_0000),
        fb(0x3b78_cc51_6000_0000),
        fb(0x39f0_1b83_8000_0000),
        fb(0x387a_2520_4000_0000),
        fb(0x36e3_8222_8000_0000),
        fb(0x3569_f31d_0000_0000),
    ];
    const TWO24: f64 = 16777216.0;
    const TWON24: f64 = 5.960464477539063e-8;
    const JK: i32 = 4; // init_jk[prec = 2]
    const JP: i32 = JK;

    let jx = x.len() as i32 - 1;
    let jv = ((e0 - 3) / 24).max(0);
    let mut q0 = e0 - 24 * (jv + 1);
    let mut f = [0.0f64; 20];
    let mut q = [0.0f64; 20];
    let mut fq = [0.0f64; 20];
    let mut iq = [0i32; 20];

    for (i, fi) in f.iter_mut().take((jx + JK + 1) as usize).enumerate() {
        let j = jv - jx + i as i32;
        *fi = if j < 0 { 0.0 } else { IPIO2[j as usize] as f64 };
    }
    for i in 0..=JK {
        let mut fw = 0.0;
        for j in 0..=jx {
            fw += x[j as usize] * f[(jx + i - j) as usize];
        }
        q[i as usize] = fw;
    }

    let mut jz = JK;
    let (mut z, n, ih) = loop {
        // Distill q[] into iq[] reversingly.
        let mut z = q[jz as usize];
        let mut i = 0usize;
        let mut j = jz;
        while j > 0 {
            let fw = ((TWON24 * z) as i32) as f64;
            iq[i] = (z - TWO24 * fw) as i32;
            z = q[(j - 1) as usize] + fw;
            i += 1;
            j -= 1;
        }
        // Compute n.
        z = scalbn(z, q0);
        z -= 8.0 * (z * 0.125).floor();
        let mut n = z as i32;
        z -= n as f64;
        let mut ih = 0;
        let top = (jz - 1) as usize;
        if q0 > 0 {
            let i = iq[top] >> (24 - q0);
            n += i;
            iq[top] -= i << (24 - q0);
            ih = iq[top] >> (23 - q0);
        } else if q0 == 0 {
            ih = iq[top] >> 23;
        } else if z >= 0.5 {
            ih = 2;
        }
        if ih > 0 {
            // q > 0.5: compute 1 - q.
            n += 1;
            let mut carry = 0;
            for v in iq.iter_mut().take(jz as usize) {
                let j = *v;
                if carry == 0 {
                    if j != 0 {
                        carry = 1;
                        *v = 0x100_0000 - j;
                    }
                } else {
                    *v = 0xff_ffff - j;
                }
            }
            match q0 {
                1 => iq[top] &= 0x7f_ffff,
                2 => iq[top] &= 0x3f_ffff,
                _ => {}
            }
            if ih == 2 {
                z = 1.0 - z;
                if carry != 0 {
                    z -= scalbn(1.0, q0);
                }
            }
        }
        // Recompute with more terms of 2/pi if the result cancelled to zero.
        if z == 0.0 {
            let mut j = 0;
            let mut i = jz - 1;
            while i >= JK {
                j |= iq[i as usize];
                i -= 1;
            }
            if j == 0 {
                let mut k = 1;
                while k <= JK && iq[(JK - k) as usize] == 0 {
                    k += 1;
                }
                for i in (jz + 1)..=(jz + k) {
                    f[(jx + i) as usize] = IPIO2[(jv + i) as usize] as f64;
                    let mut fw = 0.0;
                    for j in 0..=jx {
                        fw += x[j as usize] * f[(jx + i - j) as usize];
                    }
                    q[i as usize] = fw;
                }
                jz += k;
                continue;
            }
        }
        break (z, n, ih);
    };

    // Chop off zero terms, or break z into 24-bit pieces.
    if z == 0.0 {
        jz -= 1;
        q0 -= 24;
        while iq[jz as usize] == 0 {
            jz -= 1;
            q0 -= 24;
        }
    } else {
        z = scalbn(z, -q0);
        if z >= TWO24 {
            let fw = ((TWON24 * z) as i32) as f64;
            iq[jz as usize] = (z - TWO24 * fw) as i32;
            jz += 1;
            q0 += 24;
            iq[jz as usize] = fw as i32;
        } else {
            iq[jz as usize] = z as i32;
        }
    }
    let jz = jz as usize;
    let mut fw = scalbn(1.0, q0);
    for i in (0..=jz).rev() {
        q[i] = fw * iq[i] as f64;
        fw *= TWON24;
    }
    for i in (0..=jz).rev() {
        let mut fw = 0.0;
        let mut k = 0;
        while k <= JP as usize && k <= jz - i {
            fw += PIO2[k] * q[i + k];
            k += 1;
        }
        fq[jz - i] = fw;
    }
    let mut fw = 0.0;
    for i in (0..=jz).rev() {
        fw += fq[i];
    }
    let y0 = if ih == 0 { fw } else { -fw };
    fw = fq[0] - fw;
    for v in fq.iter().take(jz + 1).skip(1) {
        fw += *v;
    }
    let y1 = if ih == 0 { fw } else { -fw };
    (n & 7, y0, y1)
}

const PIO2_HI: f64 = fb(0x3ff9_21fb_5444_2d18);
const PIO2_LO: f64 = fb(0x3c91_a626_3314_5c07);
const PI: f64 = fb(0x4009_21fb_5444_2d18);
const PS0: f64 = fb(0x3fc5_5555_5555_5555);
const PS1: f64 = fb(0xbfd4_d612_03eb_6f7d);
const PS2: f64 = fb(0x3fc9_c155_0e88_4455);
const PS3: f64 = fb(0xbfa4_8228_b568_8f3b);
const PS4: f64 = fb(0x3f49_efe0_7501_b288);
const PS5: f64 = fb(0x3f02_3de1_0dfd_f709);
const QS1: f64 = fb(0xc003_3a27_1c8a_2d4b);
const QS2: f64 = fb(0x4000_2ae5_9c59_8ac8);
const QS3: f64 = fb(0xbfe6_066c_1b8d_0159);
const QS4: f64 = fb(0x3fb3_b8c5_b12e_9282);

/// asin/acos rational approximation: (numerator without its factor t, denominator).
#[inline(always)]
fn asin_pq(t: f64) -> (f64, f64) {
    let p = fma(t, fma(t, fma(t, fma(t, fma(t, PS5, PS4), PS3), PS2), PS1), PS0);
    let q = fma(t, fma(t, fma(t, fma(t, QS4, QS3), QS2), QS1), 1.0);
    (p, q)
}

/// `Math.asin`.
pub fn asin(x: f64) -> f64 {
    const PIO4_HI: f64 = fb(0x3fe9_21fb_5444_2d18);
    let hx = high(x);
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x3ff0_0000 {
        if ((ix - 0x3ff0_0000) as u32 | low(x)) == 0 {
            return fma(x, PIO2_HI, x * PIO2_LO);
        }
        return f64::NAN;
    }
    if ix < 0x3fe0_0000 {
        if ix < 0x3e40_0000 {
            return x;
        }
        let t = x * x;
        let (p, q) = asin_pq(t);
        return fma(x, (p * t) / q, x);
    }
    let t = (1.0 - x.abs()) * 0.5;
    let (p, q) = asin_pq(t);
    let p = p * t;
    let s = t.sqrt();
    let r = if ix >= 0x3fef_3333 {
        PIO2_HI - (2.0 * fma(s, p / q, s) - PIO2_LO)
    } else {
        let w = clear_low(s);
        let c = fma(-w, w, t) / (s + w);
        let p = fma(2.0 * s, p / q, -(PIO2_LO - 2.0 * c));
        PIO4_HI - (p - (PIO4_HI - 2.0 * w))
    };
    if hx > 0 {
        r
    } else {
        -r
    }
}

/// `Math.acos`.
pub fn acos(x: f64) -> f64 {
    let hx = high(x);
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x3ff0_0000 {
        if ((ix - 0x3ff0_0000) as u32 | low(x)) == 0 {
            return if hx > 0 { 0.0 } else { PI + 2.0 * PIO2_LO };
        }
        return f64::NAN;
    }
    if ix < 0x3fe0_0000 {
        if ix <= 0x3c60_0000 {
            return PIO2_HI + PIO2_LO;
        }
        let z = x * x;
        let (p, q) = asin_pq(z);
        let r = (p * z) / q;
        return PIO2_HI - (x - fma(-x, r, PIO2_LO));
    }
    if hx < 0 {
        let z = (1.0 + x) * 0.5;
        let (p, q) = asin_pq(z);
        let s = z.sqrt();
        let w = fma((p * z) / q, s, -PIO2_LO);
        return PI - 2.0 * (s + w);
    }
    let z = (1.0 - x) * 0.5;
    let s = z.sqrt();
    let df = clear_low(s);
    let c = fma(-df, df, z) / (s + df);
    let (p, q) = asin_pq(z);
    let w = fma((p * z) / q, s, c);
    2.0 * (df + w)
}

/// `Math.atan`.
pub fn atan(x: f64) -> f64 {
    const ATANHI: [f64; 4] = [
        fb(0x3fdd_ac67_0561_bb4f),
        fb(0x3fe9_21fb_5444_2d18),
        fb(0x3fef_730b_d281_f69b),
        fb(0x3ff9_21fb_5444_2d18),
    ];
    const ATANLO: [f64; 4] = [
        fb(0x3c7a_2b7f_222f_65e2),
        fb(0x3c81_a626_3314_5c07),
        fb(0x3c70_0788_7af0_cbbd),
        fb(0x3c91_a626_3314_5c07),
    ];
    const AT: [f64; 11] = [
        fb(0x3fd5_5555_5555_550d),
        fb(0xbfc9_9999_9998_ebc4),
        fb(0x3fc2_4924_9200_83ff),
        fb(0xbfbc_71c6_fe23_1671),
        fb(0x3fb7_45cd_c54c_206e),
        fb(0xbfb3_b0f2_af74_9a6d),
        fb(0x3fb1_0d66_a0d0_3d51),
        fb(0xbfad_de2d_52de_fd9a),
        fb(0x3fa9_7b4b_2476_0deb),
        fb(0xbfa2_b444_2c6a_6c2f),
        fb(0x3f90_ad3a_e322_da11),
    ];
    let hx = high(x);
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x4410_0000 {
        // |x| >= 2^66
        if ix > 0x7ff0_0000 || (ix == 0x7ff0_0000 && low(x) != 0) {
            return x + x;
        }
        return if hx > 0 { ATANHI[3] + ATANLO[3] } else { -ATANHI[3] - ATANLO[3] };
    }
    let mut x = x;
    let id: i32 = if ix < 0x3fdc_0000 {
        if ix < 0x3e40_0000 {
            return x;
        }
        -1
    } else {
        x = x.abs();
        if ix < 0x3ff3_0000 {
            if ix < 0x3fe6_0000 {
                x = fma(x, 2.0, -1.0) / (2.0 + x);
                0
            } else {
                x = (x - 1.0) / (x + 1.0);
                1
            }
        } else if ix < 0x4003_8000 {
            x = (x - 1.5) / fma(x, 1.5, 1.0);
            2
        } else {
            x = -1.0 / x;
            3
        }
    };
    let z = x * x;
    let w = z * z;
    let s1 = fma(w, fma(w, fma(w, fma(w, fma(w, AT[10], AT[8]), AT[6]), AT[4]), AT[2]), AT[0]);
    let s2 = fma(w, fma(w, fma(w, fma(w, AT[9], AT[7]), AT[5]), AT[3]), AT[1]) * w;
    let xs = x * fma(z, s1, s2);
    if id < 0 {
        return x - xs;
    }
    let id = id as usize;
    let z = ATANHI[id] - ((xs - ATANLO[id]) - x);
    if hx < 0 {
        -z
    } else {
        z
    }
}

/// `Math.atan2(y, x)`.
pub fn atan2(y: f64, x: f64) -> f64 {
    const TINY: f64 = 1.0e-300;
    const PI_O_4: f64 = fb(0x3fe9_21fb_5444_2d18);
    const PI_O_2: f64 = fb(0x3ff9_21fb_5444_2d18);
    const PI_LO: f64 = fb(0x3ca1_a626_3314_5c07);
    let (hx, lx) = (high(x), low(x));
    let ix = hx & 0x7fff_ffff;
    let (hy, ly) = (high(y), low(y));
    let iy = hy & 0x7fff_ffff;
    if (ix as u32 | ((lx | lx.wrapping_neg()) >> 31)) > 0x7ff0_0000
        || (iy as u32 | ((ly | ly.wrapping_neg()) >> 31)) > 0x7ff0_0000
    {
        return x + y; // NaN
    }
    if (hx.wrapping_sub(0x3ff0_0000) as u32 | lx) == 0 {
        return atan(y); // x = 1.0
    }
    let m = ((hy >> 31) & 1) | ((hx >> 30) & 2); // 2*sign(x) + sign(y)
    if (iy as u32 | ly) == 0 {
        return match m {
            0 | 1 => y,
            2 => PI + TINY,
            _ => -PI - TINY,
        };
    }
    if (ix as u32 | lx) == 0 {
        return if hy < 0 { -PI_O_2 - TINY } else { PI_O_2 + TINY };
    }
    if ix == 0x7ff0_0000 {
        return if iy == 0x7ff0_0000 {
            match m {
                0 => PI_O_4 + TINY,
                1 => -PI_O_4 - TINY,
                2 => 3.0 * PI_O_4 + TINY,
                _ => -3.0 * PI_O_4 - TINY,
            }
        } else {
            match m {
                0 => 0.0,
                1 => -0.0,
                2 => PI + TINY,
                _ => -PI - TINY,
            }
        };
    }
    if iy == 0x7ff0_0000 {
        return if hy < 0 { -PI_O_2 - TINY } else { PI_O_2 + TINY };
    }
    let k = (iy - ix) >> 20;
    let (z, m) = if k > 60 {
        (PI_O_2 + 0.5 * PI_LO, m & 1)
    } else if hx < 0 && k < -60 {
        (0.0, m)
    } else {
        (atan((y / x).abs()), m)
    };
    match m {
        0 => z,
        1 => -z,
        2 => PI - (z - PI_LO),
        _ => (z - PI_LO) - PI,
    }
}

/// `Math.exp`.
pub fn exp(x: f64) -> f64 {
    const HALF: [f64; 2] = [0.5, -0.5];
    const O_THRESHOLD: f64 = fb(0x4086_2e42_fefa_39ef);
    const U_THRESHOLD: f64 = fb(0xc087_4910_d52d_3051);
    const LN2HI: [f64; 2] = [fb(0x3fe6_2e42_fee0_0000), fb(0xbfe6_2e42_fee0_0000)];
    const LN2LO: [f64; 2] = [fb(0x3dea_39ef_3579_3c76), fb(0xbdea_39ef_3579_3c76)];
    const INVLN2: f64 = fb(0x3ff7_1547_652b_82fe);
    const P1: f64 = fb(0x3fc5_5555_5555_553e);
    const P2: f64 = fb(0xbf66_c16c_16be_bd93);
    const P3: f64 = fb(0x3f11_566a_af25_de2c);
    const P4: f64 = fb(0xbebb_bd41_c5d2_6bf1);
    const P5: f64 = fb(0x3e66_3769_72be_a4d0);
    const E: f64 = fb(0x4005_bf0a_8b14_5769);
    const TWOM1000: f64 = fb(0x0170_0000_0000_0000);
    const TWO1023: f64 = fb(0x7fe0_0000_0000_0000);

    let hx0 = high(x) as u32;
    let xsb = (hx0 >> 31) as usize;
    let hx = hx0 & 0x7fff_ffff;
    if hx >= 0x4086_2e42 {
        if hx >= 0x7ff0_0000 {
            if ((hx & 0xf_ffff) | low(x)) != 0 {
                return x + x;
            }
            return if xsb == 0 { x } else { 0.0 };
        }
        if x > O_THRESHOLD {
            return f64::INFINITY;
        }
        if x < U_THRESHOLD {
            return 0.0;
        }
    }
    let mut x = x;
    let (mut hi, mut lo, mut k) = (0.0, 0.0, 0i32);
    if hx > 0x3fd6_2e42 {
        if hx < 0x3ff0_a2b2 {
            if x == 1.0 {
                return E;
            }
            hi = x - LN2HI[xsb];
            lo = LN2LO[xsb];
            k = 1 - xsb as i32 - xsb as i32;
        } else {
            k = fma(INVLN2, x, HALF[xsb]) as i32;
            let t = k as f64;
            hi = fma(-t, LN2HI[0], x);
            lo = t * LN2LO[0];
        }
        x = hi - lo;
    } else if hx < 0x3e30_0000 {
        return 1.0 + x;
    }
    let t = x * x;
    let twopk = if k >= -1021 {
        from_words(0x3ff0_0000u32.wrapping_add((k as u32) << 20), 0)
    } else {
        from_words(0x3ff0_0000u32.wrapping_add(((k + 1000) as u32) << 20), 0)
    };
    let c = fma(-t, fma(t, fma(t, fma(t, fma(t, P5, P4), P3), P2), P1), x);
    if k == 0 {
        return 1.0 - ((x * c) / (c - 2.0) - x);
    }
    let y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi);
    if k >= -1021 {
        if k == 1024 {
            return y * 2.0 * TWO1023;
        }
        return y * twopk;
    }
    y * twopk * TWOM1000
}

const TWO54: f64 = fb(0x4350_0000_0000_0000);
const LG1: f64 = fb(0x3fe5_5555_5555_5593);
const LG2: f64 = fb(0x3fd9_9999_9997_fa04);
const LG3: f64 = fb(0x3fd2_4924_9422_9359);
const LG4: f64 = fb(0x3fcc_71c5_1d8e_78af);
const LG5: f64 = fb(0x3fc7_4664_96cb_03de);
const LG6: f64 = fb(0x3fc3_9a09_d078_c69f);
const LG7: f64 = fb(0x3fc2_f112_df3e_5244);

/// log1p kernel polynomial R(s) of fdlibm log/log2 (s = f / (2 + f)).
#[inline(always)]
fn log_r(s: f64) -> f64 {
    let z = s * s;
    let w = z * z;
    let t1 = fma(w, LG6, LG4);
    let t2 = fma(w, fma(w, fma(w, LG7, LG5), LG3), LG1) * z;
    fma(w, fma(w, t1, LG2), t2)
}

/// Splits positive finite normal-or-subnormal `x` into (k, f) with x = 2^k (1 + f),
/// sqrt(2)/2 < 1 + f < sqrt(2); also returns the masked high word fdlibm keeps testing.
#[inline(always)]
fn log_reduce(x: f64, mut hx: i32, mut k: i32) -> (i32, f64, i32) {
    k += (hx >> 20) - 1023;
    hx &= 0x000f_ffff;
    let i = (hx + 0x95f64) & 0x10_0000;
    let x = from_words((hx | (i ^ 0x3ff0_0000)) as u32, low(x));
    (k + (i >> 20), x - 1.0, hx)
}

/// `Math.log`.
pub fn log(x: f64) -> f64 {
    const LN2_HI: f64 = fb(0x3fe6_2e42_fee0_0000);
    const LN2_LO: f64 = fb(0x3dea_39ef_3579_3c76);
    let mut x = x;
    let mut hx = high(x);
    let mut k = 0;
    if hx < 0x0010_0000 {
        if ((hx & 0x7fff_ffff) as u32 | low(x)) == 0 {
            return f64::NEG_INFINITY;
        }
        if hx < 0 {
            return f64::NAN;
        }
        k -= 54;
        x *= TWO54;
        hx = high(x);
    }
    if hx >= 0x7ff0_0000 {
        return x + x;
    }
    let (k, f, hx) = log_reduce(x, hx, k);
    if (0x000f_ffff & (2 + hx)) < 3 {
        // -2^-20 <= f < 2^-20
        if f == 0.0 {
            if k == 0 {
                return 0.0;
            }
            let dk = k as f64;
            return fma(dk, LN2_HI, dk * LN2_LO);
        }
        let r = (f * f) * fma(-f, 0.333_333_333_333_333_3, 0.5);
        if k == 0 {
            return f - r;
        }
        let dk = k as f64;
        return fma(dk, LN2_HI, -(fma(-dk, LN2_LO, r) - f));
    }
    let s = f / (2.0 + f);
    let dk = k as f64;
    let r = log_r(s);
    if ((hx - 0x6147a) | (0x6b851 - hx)) > 0 {
        let hfsq = 0.5 * f * f;
        let sr = s * (hfsq + r);
        if k == 0 {
            return f - (hfsq - sr);
        }
        fma(dk, LN2_HI, -((hfsq - fma(dk, LN2_LO, sr)) - f))
    } else {
        let sr = s * (f - r);
        if k == 0 {
            return f - sr;
        }
        fma(dk, LN2_HI, -(fma(-dk, LN2_LO, sr) - f))
    }
}

/// `Math.log2`.
pub fn log2(x: f64) -> f64 {
    const IVLN2HI: f64 = fb(0x3ff7_1547_6520_0000);
    const IVLN2LO: f64 = fb(0x3de7_05fc_2eef_a200);
    let mut x = x;
    let mut hx = high(x);
    let mut k = 0;
    if hx < 0x0010_0000 {
        if ((hx & 0x7fff_ffff) as u32 | low(x)) == 0 {
            return f64::NEG_INFINITY;
        }
        if hx < 0 {
            return f64::NAN;
        }
        k -= 54;
        x *= TWO54;
        hx = high(x);
    }
    if hx >= 0x7ff0_0000 {
        return x + x;
    }
    if hx == 0x3ff0_0000 && low(x) == 0 {
        return 0.0;
    }
    let (k, f, _) = log_reduce(x, hx, k);
    let y = k as f64;
    let hf = 0.5 * f; // hfsq = hf * f, fused into every use
    let s = f / (2.0 + f);
    let rr = log_r(s);
    let hi = clear_low(fma(-hf, f, f));
    let lo = fma(s, fma(hf, f, rr), fma(-hf, f, f - hi));
    let val_lo = fma(lo + hi, IVLN2LO, lo * IVLN2HI);
    let w = fma(hi, IVLN2HI, y);
    let val_lo = fma(hi, IVLN2HI, y - w) + val_lo;
    val_lo + w
}

/// `Math.cbrt`.
pub fn cbrt(x: f64) -> f64 {
    const B1: u32 = 715_094_163;
    const B2: u32 = 696_219_795;
    const P0: f64 = fb(0x3ffe_03e6_0f61_e692);
    const P1: f64 = fb(0xbffe_28e0_92f0_2420);
    const P2: f64 = fb(0x3ff9_f160_4a49_d6c2);
    const P3: f64 = fb(0xbfe8_44cb_bee7_51d9);
    const P4: f64 = fb(0x3fc2_b000_d4e4_edd7);
    let hx0 = high(x) as u32;
    let sign = hx0 & 0x8000_0000;
    let hx = hx0 ^ sign;
    if hx >= 0x7ff0_0000 {
        return x + x;
    }
    let mut t = if hx < 0x0010_0000 {
        if (hx | low(x)) == 0 {
            return x;
        }
        let t = TWO54 * x;
        from_words(sign | ((high(t) as u32 & 0x7fff_ffff) / 3 + B2), 0)
    } else {
        from_words(sign | (hx / 3 + B1), 0)
    };
    // cbrt to 23 bits.
    let r = (t * t) * (t / x);
    t *= fma((r * r) * r, fma(r, P4, P3), fma(r, fma(r, P2, P1), P0));
    // Round t away from zero to 23 bits.
    t = f64::from_bits((t.to_bits().wrapping_add(0x8000_0000)) & 0xffff_ffff_c000_0000);
    // One Newton step to 53 bits.
    let s = t * t;
    let r = x / s;
    let w = t + t;
    let r = (r - t) / (w + r);
    fma(t, r, t)
}

/// `Math.pow(x, y)` / `x ** y`: V8's `math::pow` (JS special cases, then std::pow = glibc).
pub fn pow(x: f64, y: f64) -> f64 {
    if y.is_nan() {
        return f64::NAN;
    }
    if y.is_infinite() && (x == 1.0 || x == -1.0) {
        return f64::NAN;
    }
    if y == 2.0 {
        return x * x;
    }
    if y == 0.5 {
        if x.is_infinite() {
            return f64::INFINITY;
        }
        return (x + 0.0).sqrt();
    }
    glibc_pow(x, y)
}

const POW_SIGN_BIAS: u64 = 0x800 << 7;

#[inline(always)]
fn top12(x: f64) -> u32 {
    (x.to_bits() >> 52) as u32
}

/// 0: y is not an integer, 1: odd integer, 2: even integer (iy = bits of a finite nonzero y).
fn pow_checkint(iy: u64) -> u32 {
    let e = (iy >> 52 & 0x7ff) as u32;
    if e < 0x3ff {
        return 0;
    }
    if e > 0x3ff + 52 {
        return 2;
    }
    if iy & ((1u64 << (0x3ff + 52 - e)) - 1) != 0 {
        return 0;
    }
    if iy & (1u64 << (0x3ff + 52 - e)) != 0 {
        return 1;
    }
    2
}

/// True for the bits of 0, infinity or NaN.
#[inline(always)]
fn pow_zeroinfnan(i: u64) -> bool {
    (i << 1).wrapping_sub(1) >= (f64::INFINITY.to_bits() << 1) - 1
}

fn pow_oflow(sign: u64) -> f64 {
    if sign != 0 {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    }
}

fn pow_uflow(sign: u64) -> f64 {
    if sign != 0 {
        -0.0
    } else {
        0.0
    }
}

/// glibc 2.44 `pow` (sysdeps/ieee754/dbl-64/e_pow.c) as built for x86-64-v3.
fn glibc_pow(x: f64, y: f64) -> f64 {
    let mut sign_bias = 0u64;
    let mut ix = x.to_bits();
    let iy = y.to_bits();
    let mut topx = top12(x);
    let topy = top12(y);
    if topx.wrapping_sub(0x001) >= 0x7ff - 0x001 || (topy & 0x7ff).wrapping_sub(0x3be) >= 0x43e - 0x3be {
        if pow_zeroinfnan(iy) {
            if iy << 1 == 0 {
                return 1.0;
            }
            if ix == ONE_BITS {
                return 1.0;
            }
            if ix << 1 > f64::INFINITY.to_bits() << 1 || iy << 1 > f64::INFINITY.to_bits() << 1 {
                return x + y;
            }
            if ix << 1 == ONE_BITS << 1 {
                return 1.0;
            }
            if (ix << 1 < ONE_BITS << 1) == (iy >> 63 == 0) {
                return 0.0;
            }
            return y * y;
        }
        if pow_zeroinfnan(ix) {
            let mut x2 = x * x;
            if ix >> 63 != 0 && pow_checkint(iy) == 1 {
                x2 = -x2;
            }
            return if iy >> 63 != 0 { 1.0 / x2 } else { x2 };
        }
        // x and y are nonzero finite.
        if ix >> 63 != 0 {
            match pow_checkint(iy) {
                0 => return f64::NAN,
                1 => sign_bias = POW_SIGN_BIAS,
                _ => {}
            }
            ix &= 0x7fff_ffff_ffff_ffff;
            topx &= 0x7ff;
        }
        if (topy & 0x7ff).wrapping_sub(0x3be) >= 0x43e - 0x3be {
            if ix == ONE_BITS {
                return 1.0;
            }
            if (topy & 0x7ff) < 0x3be {
                // |y| < 2^-65: x^y ~= 1 + y*log(x).
                return if ix > ONE_BITS { 1.0 + y } else { 1.0 - y };
            }
            return if (ix > ONE_BITS) == (topy < 0x800) { pow_oflow(0) } else { pow_uflow(0) };
        }
        if topx == 0 {
            // Normalize subnormal x so the exponent becomes negative.
            ix = (x * fb(0x4330_0000_0000_0000)).to_bits();
            ix &= 0x7fff_ffff_ffff_ffff;
            ix = ix.wrapping_sub(52 << 52);
        }
    }
    let (hi, lo) = pow_log_inline(ix);
    let ehi = y * hi;
    let elo = fma(y, lo, fma(y, hi, -ehi));
    pow_exp_inline(ehi, elo, sign_bias)
}

/// log(x) as hi + tail with ~15 extra bits (glibc pow's log_inline, FMA variant).
fn pow_log_inline(ix: u64) -> (f64, f64) {
    const OFF: u64 = 0x3fe6_9555_0000_0000;
    const LN2HI: f64 = fb(0x3fe6_2e42_fefa_3800);
    const LN2LO: f64 = fb(0x3d2e_f357_93c7_6730);
    const A: [f64; 7] = [
        fb(0xbfe0_0000_0000_0000),
        fb(0xbfe5_5555_5555_5560),
        fb(0x3fe0_0000_0000_0006),
        fb(0x3fe9_9999_9959_554e),
        fb(0xbfe5_5555_5529_a47a),
        fb(0xbff2_495b_9b48_45e9),
        fb(0x3ff0_002b_8b26_3fc3),
    ];
    let tmp = ix.wrapping_sub(OFF);
    let i = ((tmp >> (52 - 7)) % 128) as usize;
    let k = ((tmp as i64) >> 52) as i32;
    let iz = ix.wrapping_sub(tmp & (0xfff << 52));
    let z = f64::from_bits(iz);
    let kd = k as f64;
    let [invc, logc, logctail] = POW_LOG_TAB[i].map(f64::from_bits);
    let r = fma(z, invc, -1.0);
    let t1 = fma(kd, LN2HI, logc);
    let t2 = t1 + r;
    let lo1 = fma(kd, LN2LO, logctail);
    let lo2 = t1 - t2 + r;
    let ar = A[0] * r;
    let ar2 = r * ar;
    let ar3 = r * ar2;
    let hi = t2 + ar2;
    let lo3 = fma(ar, r, -ar2);
    let lo4 = t2 - hi + ar2;
    let p = fma(ar2, fma(ar2, fma(r, A[6], A[5]), fma(r, A[4], A[3])), fma(r, A[2], A[1]));
    let lo = fma(ar3, p, lo1 + lo2 + lo3 + lo4);
    let y = hi + lo;
    (y, hi - y + lo)
}

/// sign * exp(x + xtail) (glibc pow's exp_inline, FMA variant).
fn pow_exp_inline(x: f64, xtail: f64, sign_bias: u64) -> f64 {
    const INVLN2N: f64 = fb(0x4067_1547_652b_82fe);
    const NEGLN2HIN: f64 = fb(0xbf76_2e42_fefa_0000);
    const NEGLN2LON: f64 = fb(0xbd0c_f79a_bc9e_3b3a);
    const SHIFT: f64 = fb(0x4338_0000_0000_0000);
    const C2: f64 = fb(0x3fdf_ffff_ffff_fdbd);
    const C3: f64 = fb(0x3fc5_5555_5555_543c);
    const C4: f64 = fb(0x3fa5_5555_cf17_2b91);
    const C5: f64 = fb(0x3f81_1111_67a4_d017);
    const TOP_TINY: u32 = 0x3c9; // top12(0x1p-54)
    const TOP_512: u32 = 0x408; // top12(512.0)
    const TOP_1024: u32 = 0x409; // top12(1024.0)

    let mut abstop = top12(x) & 0x7ff;
    if abstop.wrapping_sub(TOP_TINY) >= TOP_512 - TOP_TINY {
        if abstop.wrapping_sub(TOP_TINY) >= 0x8000_0000 {
            let one = 1.0 + x;
            return if sign_bias != 0 { -one } else { one };
        }
        if abstop >= TOP_1024 {
            return if x.to_bits() >> 63 != 0 { pow_uflow(sign_bias) } else { pow_oflow(sign_bias) };
        }
        abstop = 0; // large |x|: handled by pow_specialcase
    }
    let kd = fma(x, INVLN2N, SHIFT);
    let ki = kd.to_bits();
    let kd = kd - SHIFT;
    let r = fma(kd, NEGLN2LON, fma(kd, NEGLN2HIN, x)) + xtail;
    let idx = 2 * (ki % 128) as usize;
    let top = ki.wrapping_add(sign_bias) << 45;
    let tail = f64::from_bits(EXP_TAB[idx]);
    let sbits = EXP_TAB[idx + 1].wrapping_add(top);
    let r2 = r * r;
    let tmp = fma(r2 * r2, fma(r, C5, C4), fma(r2, fma(r, C3, C2), tail + r));
    if abstop == 0 {
        return pow_specialcase(tmp, sbits, ki);
    }
    let scale = f64::from_bits(sbits);
    fma(scale, tmp, scale)
}

/// scale * (1 + tmp) where the exponent of scale may be out of range (overflow/subnormal).
fn pow_specialcase(tmp: f64, sbits: u64, ki: u64) -> f64 {
    if ki & 0x8000_0000 == 0 {
        // k > 0: the exponent of scale might have overflowed by <= 460.
        let scale = f64::from_bits(sbits.wrapping_sub(1009u64 << 52));
        return fma(scale, tmp, scale) * fb(0x7f00_0000_0000_0000);
    }
    // k < 0: careful rounding in the subnormal range.
    let sbits = sbits.wrapping_add(1022u64 << 52);
    let scale = f64::from_bits(sbits);
    let st = scale * tmp;
    let mut y = scale + st;
    if y.abs() < 1.0 {
        let one = if y < 0.0 { -1.0 } else { 1.0 };
        let lo = scale - y + st;
        let hi = one + y;
        let lo = one - hi + y + lo;
        y = (hi + lo) - one;
        if y == 0.0 {
            y = f64::from_bits(sbits & 0x8000_0000_0000_0000);
        }
    }
    fb(0x0010_0000_0000_0000) * y
}

/// `Math.hypot(a, b)`.
pub fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    if a == f64::INFINITY || b == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let max = if a > b { a } else { b };
    if max == 0.0 {
        return 0.0;
    }
    ((a / max) * (a / max) + (b / max) * (b / max)).sqrt() * max
}

/// `Math.hypot(...v)` (V8 Torque `MathHypot`: fast paths for up to 3 arguments, else
/// a Kahan-compensated sum).
pub fn hypot_n(v: &[f64]) -> f64 {
    match *v {
        [] => 0.0,
        [a] => a.abs(),
        [a, b] => hypot(a, b),
        [a, b, c] => {
            let (a, b, c) = (a.abs(), b.abs(), c.abs());
            if a == f64::INFINITY || b == f64::INFINITY || c == f64::INFINITY {
                return f64::INFINITY;
            }
            if a.is_nan() || b.is_nan() || c.is_nan() {
                return f64::NAN;
            }
            let max = if a > b { a } else { b };
            let max = if max > c { max } else { c };
            if max == 0.0 {
                return 0.0;
            }
            let power_a = (a / max) * (a / max);
            let power_b = (b / max) * (b / max);
            let compensation = (power_a + power_b) - power_a - power_b;
            let power_c = (c / max) * (c / max) - compensation;
            (power_a + power_b + power_c).sqrt() * max
        }
        _ => {
            let mut max = 0.0f64;
            let mut nan = false;
            for &x in v {
                if x.is_nan() {
                    nan = true;
                } else if x.abs() > max {
                    max = x.abs();
                }
            }
            if max == f64::INFINITY {
                return f64::INFINITY;
            }
            if nan {
                return f64::NAN;
            }
            if max == 0.0 {
                return 0.0;
            }
            let mut sum = 0.0f64;
            let mut compensation = 0.0f64;
            for &x in v {
                // NaN entries can't reach here; V8 leaves their slots at 0.
                let n = x.abs() / max;
                let summand = n * n - compensation;
                let preliminary = sum + summand;
                compensation = (preliminary - sum) - summand;
                sum = preliminary;
            }
            sum.sqrt() * max
        }
    }
}

/// `Math.round`: nearest integer, ties toward +Infinity, -0 kept for -0.5 <= x <= -0.
pub fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let r = x.ceil();
    if r - 0.5 > x {
        r - 1.0
    } else {
        r
    }
}

/// `Math.sign`.
pub fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// `Math.max(a, b)`.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == b && b.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Math.max(...v)`; empty → -Infinity.
pub fn max_n(v: &[f64]) -> f64 {
    v.iter().fold(f64::NEG_INFINITY, |m, &x| max(m, x))
}

/// `Math.min(...v)`; empty → Infinity.
pub fn min_n(v: &[f64]) -> f64 {
    v.iter().fold(f64::INFINITY, |m, &x| min(m, x))
}

/// ToInt32 (`x | 0`, operands of bitwise operators).
pub fn i32(x: f64) -> i32 {
    u32(x) as i32
}

/// ToUint32 (`x >>> 0`).
pub fn u32(x: f64) -> u32 {
    if x.is_finite() && x.abs() < 2147483648.0 {
        return x as i32 as u32;
    }
    if !x.is_finite() {
        return 0;
    }
    // |trunc(x)| < 2^1024; fmod by 2^32 is exact and keeps the sign.
    (x.trunc() % 4294967296.0) as i64 as u32
}

// ---------------------------------------------------------------------------
// Number formatting
// ---------------------------------------------------------------------------

/// Shortest round-trip decimal digits of a finite positive `x`: (digits, n) with
/// x ≈ 0.d1d2… × 10^n. Of two equally short candidates equally close to `x`, V8 picks the
/// even one; Rust's formatter rounds such exact ties up, so those are redone here.
fn shortest_digits(x: f64) -> (Vec<u8>, i32) {
    let s = format!("{:e}", x);
    let (mant, exp) = s.split_once('e').unwrap();
    let digits: Vec<u8> = mant.bytes().filter(|&b| b != b'.').collect();
    let n = exp.parse::<i32>().unwrap() + 1;
    let k = digits.len() as i32;
    if digits[digits.len() - 1] % 2 == 1 {
        // Odd last digit: if x lies exactly halfway to a neighbour, the neighbour is even.
        let d: u64 = std::str::from_utf8(&digits).unwrap().parse().unwrap();
        let q = n - k - 1;
        let alt = if is_exactly(10 * d + 5, q, x) {
            Some(d + 1)
        } else if is_exactly(10 * d - 5, q, x) {
            Some(d - 1)
        } else {
            None
        };
        if let Some(alt) = alt {
            if format!("{alt}e{}", n - k).parse::<f64>() == Ok(x) {
                let s = alt.to_string();
                return (s.trim_end_matches('0').bytes().collect(), n + s.len() as i32 - k);
            }
        }
    }
    (digits, n)
}

/// Whether d × 10^q equals the finite positive `x` exactly.
fn is_exactly(d: u64, q: i32, x: f64) -> bool {
    let bits = x.to_bits();
    let be = (bits >> 52) as i32;
    let frac = bits & ((1 << 52) - 1);
    let (m, e) = if be == 0 { (frac, -1074) } else { (frac | 1 << 52, be - 1075) };
    let (m, e) = (m >> m.trailing_zeros(), e + m.trailing_zeros() as i32);
    // d × 10^q = (d × 5^q) × 2^q; 5^28 exceeds any d < 2^64, so larger |q| is never exact.
    if !(-27..=27).contains(&q) {
        return false;
    }
    let p5 = 5u128.pow(q.unsigned_abs());
    let mut v = d as u128;
    if q >= 0 {
        v *= p5;
    } else if v.is_multiple_of(p5) {
        v /= p5;
    } else {
        return false;
    }
    let t = v.trailing_zeros();
    v >> t == m as u128 && q + t as i32 == e
}

/// `Number.prototype.toString()` (radix 10).
pub fn num_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    let mut out = String::new();
    if x < 0.0 {
        out.push('-');
    }
    let (d, n) = shortest_digits(x.abs());
    let k = d.len() as i32;
    let digits = |r: std::ops::Range<usize>| std::str::from_utf8(&d[r]).unwrap();
    if k <= n && n <= 21 {
        out.push_str(digits(0..d.len()));
        for _ in 0..(n - k) {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        out.push_str(digits(0..n as usize));
        out.push('.');
        out.push_str(digits(n as usize..d.len()));
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) {
            out.push('0');
        }
        out.push_str(digits(0..d.len()));
    } else {
        let e = n - 1;
        out.push_str(digits(0..1));
        if k > 1 {
            out.push('.');
            out.push_str(digits(1..d.len()));
        }
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    }
    out
}

/// `Number.prototype.toFixed(digits)`: exact decimal value, ties away from zero.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.abs() >= 1e21 {
        return num_to_string(x);
    }
    let a = x.abs();
    let mut s = if is_fixed_tie(a, digits) {
        // The decimal expansion ends exactly in a 5 at position digits+1: round it up.
        let mut b = format!("{:.*}", digits + 1, a).into_bytes();
        b.pop();
        let mut i = b.len();
        loop {
            if i == 0 {
                b.insert(0, b'1');
                break;
            }
            i -= 1;
            match b[i] {
                b'.' => continue,
                b'9' => b[i] = b'0',
                c => {
                    b[i] = c + 1;
                    break;
                }
            }
        }
        if digits == 0 {
            b.pop(); // trailing '.'
        }
        String::from_utf8(b).unwrap()
    } else {
        format!("{:.*}", digits, a)
    };
    if x < 0.0 {
        s.insert(0, '-');
    }
    s
}

/// True when `a * 10^digits` (a > 0 finite) has a fractional part of exactly one half.
fn is_fixed_tie(a: f64, digits: usize) -> bool {
    if a == 0.0 {
        return false;
    }
    let bits = a.to_bits();
    let be = ((bits >> 52) & 0x7ff) as i64;
    let (m, e) = if be == 0 {
        (bits & ((1 << 52) - 1), -1074i64)
    } else {
        ((bits & ((1 << 52) - 1)) | (1 << 52), be - 1075)
    };
    // a * 2 * 10^digits = m * 5^digits * 2^(e + 1 + digits) is an odd integer.
    m.trailing_zeros() as i64 + e + 1 + digits as i64 == 0
}

// ---------------------------------------------------------------------------
// JSON
// ---------------------------------------------------------------------------

/// A JSON value whose objects keep JS property order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// Property `key` of an object.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        match self {
            Json::Obj(m) => m.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    /// Assigns `obj[key] = val` with JS property order: an existing key keeps its position,
    /// array-index keys sort numerically before all other keys, other new keys append.
    /// Panics if `self` is not an object.
    pub fn set(&mut self, key: impl Into<String>, val: Json) {
        let Json::Obj(m) = self else {
            panic!("Json::set on a non-object");
        };
        let key = key.into();
        if let Some(slot) = m.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = val;
            return;
        }
        match array_index(&key) {
            Some(i) => {
                let pos = m
                    .iter()
                    .position(|(k, _)| array_index(k).is_none_or(|j| j > i))
                    .unwrap_or(m.len());
                m.insert(pos, (key, val));
            }
            None => m.push((key, val)),
        }
    }
}

impl From<f64> for Json {
    fn from(n: f64) -> Json {
        Json::Num(n)
    }
}
impl From<bool> for Json {
    fn from(b: bool) -> Json {
        Json::Bool(b)
    }
}
impl From<&str> for Json {
    fn from(s: &str) -> Json {
        Json::Str(s.to_string())
    }
}
impl From<String> for Json {
    fn from(s: String) -> Json {
        Json::Str(s)
    }
}
impl From<Vec<Json>> for Json {
    fn from(a: Vec<Json>) -> Json {
        Json::Arr(a)
    }
}

/// The value of `key` if it is an array index ("0", "1", … up to 2^32 - 2, canonical form).
fn array_index(key: &str) -> Option<u32> {
    let b = key.as_bytes();
    if b.is_empty() || b.len() > 10 || (b.len() > 1 && b[0] == b'0') || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let v: u64 = key.parse().ok()?;
    (v < u32::MAX as u64).then_some(v as u32)
}

/// `JSON.parse(s)` (strict JSON; duplicate keys keep the first position and the last value).
pub fn json_parse(s: &str) -> Result<Json, String> {
    let mut p = Parser { b: s.as_bytes(), i: 0 };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return Err(p.err("Unexpected non-whitespace character after JSON"));
    }
    Ok(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn err(&self, msg: &str) -> String {
        format!("{msg} at position {}", self.i)
    }

    fn ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.b.get(self.i) {
            self.i += 1;
        }
    }

    fn lit(&mut self, word: &str, v: Json) -> Result<Json, String> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(v)
        } else {
            Err(self.err("Unexpected token"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 512 {
            return Err(self.err("JSON nested too deeply"));
        }
        match self.b.get(self.i) {
            None => Err(self.err("Unexpected end of JSON input")),
            Some(b'n') => self.lit("null", Json::Null),
            Some(b't') => self.lit("true", Json::Bool(true)),
            Some(b'f') => self.lit("false", Json::Bool(false)),
            Some(b'"') => self.string().map(Json::Str),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'[') => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Json::Arr(a));
                }
                loop {
                    self.ws();
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(a));
                        }
                        _ => return Err(self.err("Expected ',' or ']' after array element")),
                    }
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut o = Json::Obj(Vec::new());
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(o);
                }
                loop {
                    self.ws();
                    if self.b.get(self.i) != Some(&b'"') {
                        return Err(self.err("Expected double-quoted property name"));
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return Err(self.err("Expected ':' after property name"));
                    }
                    self.i += 1;
                    self.ws();
                    let v = self.value(depth + 1)?;
                    o.set(k, v);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(o);
                        }
                        _ => return Err(self.err("Expected ',' or '}' after property value")),
                    }
                }
            }
            Some(_) => Err(self.err("Unexpected token")),
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.i;
        while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        self.i - start
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        if self.b[self.i] == b'-' {
            self.i += 1;
        }
        match self.b.get(self.i) {
            Some(b'0') => self.i += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(self.err("No number after minus sign")),
        }
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            if self.digits() == 0 {
                return Err(self.err("Unterminated fractional number"));
            }
        }
        if let Some(b'e' | b'E') = self.b.get(self.i) {
            self.i += 1;
            if let Some(b'+' | b'-') = self.b.get(self.i) {
                self.i += 1;
            }
            if self.digits() == 0 {
                return Err(self.err("Exponent part is missing a number"));
            }
        }
        let text = std::str::from_utf8(&self.b[start..self.i]).unwrap();
        text.parse::<f64>().map(Json::Num).map_err(|e| self.err(&e.to_string()))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let h = self.b.get(self.i..self.i + 4).ok_or_else(|| self.err("Bad Unicode escape"))?;
        let s = std::str::from_utf8(h).map_err(|_| self.err("Bad Unicode escape"))?;
        if !s.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(self.err("Bad Unicode escape"));
        }
        self.i += 4;
        Ok(u32::from_str_radix(s, 16).unwrap())
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // opening quote
        let mut out = String::new();
        loop {
            let start = self.i;
            while let Some(&c) = self.b.get(self.i) {
                if c == b'"' || c == b'\\' || c < 0x20 {
                    break;
                }
                self.i += 1;
            }
            out.push_str(std::str::from_utf8(&self.b[start..self.i]).unwrap());
            match self.b.get(self.i) {
                None => return Err(self.err("Unterminated string in JSON")),
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.i += 1;
                    let c = *self.b.get(self.i).ok_or_else(|| self.err("Unterminated string in JSON"))?;
                    self.i += 1;
                    match c {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let u = self.hex4()?;
                            let cp = if (0xd800..0xdc00).contains(&u)
                                && self.b.get(self.i..self.i + 2) == Some(b"\\u")
                            {
                                let save = self.i;
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xdc00..0xe000).contains(&lo) {
                                    0x10000 + ((u - 0xd800) << 10) + (lo - 0xdc00)
                                } else {
                                    self.i = save;
                                    u
                                }
                            } else {
                                u
                            };
                            // Lone surrogates cannot live in a Rust string.
                            out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        }
                        _ => return Err(self.err("Bad escaped character in JSON")),
                    }
                }
                Some(_) => return Err(self.err("Bad control character in string literal in JSON")),
            }
        }
    }
}

/// `JSON.stringify(v, null, indent)` (indent 0 = compact; capped at 10 like JS).
pub fn json_stringify(v: &Json, indent: usize) -> String {
    let mut out = String::new();
    let gap = " ".repeat(indent.min(10));
    write_json(&mut out, v, &gap, &mut String::new());
    out
}

fn write_json(out: &mut String, v: &Json, gap: &str, cur: &mut String) {
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Num(n) => {
            if n.is_finite() {
                out.push_str(&num_to_string(*n));
            } else {
                out.push_str("null");
            }
        }
        Json::Str(s) => quote_json(out, s),
        Json::Arr(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            let outer = cur.len();
            cur.push_str(gap);
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !gap.is_empty() {
                    out.push('\n');
                    out.push_str(cur);
                }
                write_json(out, x, gap, cur);
            }
            cur.truncate(outer);
            if !gap.is_empty() {
                out.push('\n');
                out.push_str(cur);
            }
            out.push(']');
        }
        Json::Obj(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            // JS lists array-index keys first, in ascending order.
            let ordered: Vec<&(String, Json)>;
            let entries: Vec<&(String, Json)> = if m.iter().any(|(k, _)| array_index(k).is_some()) {
                let mut idx: Vec<_> = m.iter().filter(|(k, _)| array_index(k).is_some()).collect();
                idx.sort_by_key(|(k, _)| array_index(k));
                idx.extend(m.iter().filter(|(k, _)| array_index(k).is_none()));
                ordered = idx;
                ordered
            } else {
                m.iter().collect()
            };
            let outer = cur.len();
            cur.push_str(gap);
            out.push('{');
            for (i, (k, x)) in entries.into_iter().map(|e| (&e.0, &e.1)).enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !gap.is_empty() {
                    out.push('\n');
                    out.push_str(cur);
                }
                quote_json(out, k);
                out.push(':');
                if !gap.is_empty() {
                    out.push(' ');
                }
                write_json(out, x, gap, cur);
            }
            cur.truncate(outer);
            if !gap.is_empty() {
                out.push('\n');
                out.push_str(cur);
            }
            out.push('}');
        }
    }
}

fn quote_json(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------------
// glibc pow tables (sysdeps/ieee754/dbl-64/e_pow_log_data.c, e_exp_data.c)
// ---------------------------------------------------------------------------

/// glibc `__pow_log_data.tab`: (1/c, log(c), log(c) tail) as bits.
#[rustfmt::skip]
const POW_LOG_TAB: [[u64; 3]; 128] = [
    [0x3ff6a00000000000, 0xbfd62c82f2b9c800, 0x3cfab42428375680],
    [0x3ff6800000000000, 0xbfd5d1bdbf580800, 0xbd1ca508d8e0f720],
    [0x3ff6600000000000, 0xbfd5767717455800, 0xbd2362a4d5b6506d],
    [0x3ff6400000000000, 0xbfd51aad872df800, 0xbce684e49eb067d5],
    [0x3ff6200000000000, 0xbfd4be5f95777800, 0xbd041b6993293ee0],
    [0x3ff6000000000000, 0xbfd4618bc21c6000, 0x3d13d82f484c84cc],
    [0x3ff5e00000000000, 0xbfd404308686a800, 0x3cdc42f3ed820b3a],
    [0x3ff5c00000000000, 0xbfd3a64c55694800, 0x3d20b1c686519460],
    [0x3ff5a00000000000, 0xbfd347dd9a988000, 0x3d25594dd4c58092],
    [0x3ff5800000000000, 0xbfd2e8e2bae12000, 0x3d267b1e99b72bd8],
    [0x3ff5600000000000, 0xbfd2895a13de8800, 0x3d15ca14b6cfb03f],
    [0x3ff5600000000000, 0xbfd2895a13de8800, 0x3d15ca14b6cfb03f],
    [0x3ff5400000000000, 0xbfd22941fbcf7800, 0xbd165a242853da76],
    [0x3ff5200000000000, 0xbfd1c898c1699800, 0xbd1fafbc68e75404],
    [0x3ff5000000000000, 0xbfd1675cababa800, 0x3d1f1fc63382a8f0],
    [0x3ff4e00000000000, 0xbfd1058bf9ae4800, 0xbd26a8c4fd055a66],
    [0x3ff4c00000000000, 0xbfd0a324e2739000, 0xbd0c6bee7ef4030e],
    [0x3ff4a00000000000, 0xbfd0402594b4d000, 0xbcf036b89ef42d7f],
    [0x3ff4a00000000000, 0xbfd0402594b4d000, 0xbcf036b89ef42d7f],
    [0x3ff4800000000000, 0xbfcfb9186d5e4000, 0x3d0d572aab993c87],
    [0x3ff4600000000000, 0xbfcef0adcbdc6000, 0x3d2b26b79c86af24],
    [0x3ff4400000000000, 0xbfce27076e2af000, 0xbd172f4f543fff10],
    [0x3ff4200000000000, 0xbfcd5c216b4fc000, 0x3d21ba91bbca681b],
    [0x3ff4000000000000, 0xbfcc8ff7c79aa000, 0x3d27794f689f8434],
    [0x3ff4000000000000, 0xbfcc8ff7c79aa000, 0x3d27794f689f8434],
    [0x3ff3e00000000000, 0xbfcbc286742d9000, 0x3d194eb0318bb78f],
    [0x3ff3c00000000000, 0xbfcaf3c94e80c000, 0x3cba4e633fcd9066],
    [0x3ff3a00000000000, 0xbfca23bc1fe2b000, 0xbd258c64dc46c1ea],
    [0x3ff3a00000000000, 0xbfca23bc1fe2b000, 0xbd258c64dc46c1ea],
    [0x3ff3800000000000, 0xbfc9525a9cf45000, 0xbd2ad1d904c1d4e3],
    [0x3ff3600000000000, 0xbfc87fa06520d000, 0x3d2bbdbf7fdbfa09],
    [0x3ff3400000000000, 0xbfc7ab890210e000, 0x3d2bdb9072534a58],
    [0x3ff3400000000000, 0xbfc7ab890210e000, 0x3d2bdb9072534a58],
    [0x3ff3200000000000, 0xbfc6d60fe719d000, 0xbd10e46aa3b2e266],
    [0x3ff3000000000000, 0xbfc5ff3070a79000, 0xbd1e9e439f105039],
    [0x3ff3000000000000, 0xbfc5ff3070a79000, 0xbd1e9e439f105039],
    [0x3ff2e00000000000, 0xbfc526e5e3a1b000, 0xbd20de8b90075b8f],
    [0x3ff2c00000000000, 0xbfc44d2b6ccb8000, 0x3d170cc16135783c],
    [0x3ff2c00000000000, 0xbfc44d2b6ccb8000, 0x3d170cc16135783c],
    [0x3ff2a00000000000, 0xbfc371fc201e9000, 0x3cf178864d27543a],
    [0x3ff2800000000000, 0xbfc29552f81ff000, 0xbd248d301771c408],
    [0x3ff2600000000000, 0xbfc1b72ad52f6000, 0xbd2e80a41811a396],
    [0x3ff2600000000000, 0xbfc1b72ad52f6000, 0xbd2e80a41811a396],
    [0x3ff2400000000000, 0xbfc0d77e7cd09000, 0x3d0a699688e85bf4],
    [0x3ff2400000000000, 0xbfc0d77e7cd09000, 0x3d0a699688e85bf4],
    [0x3ff2200000000000, 0xbfbfec9131dbe000, 0xbd2575545ca333f2],
    [0x3ff2000000000000, 0xbfbe27076e2b0000, 0x3d2a342c2af0003c],
    [0x3ff2000000000000, 0xbfbe27076e2b0000, 0x3d2a342c2af0003c],
    [0x3ff1e00000000000, 0xbfbc5e548f5bc000, 0xbd1d0c57585fbe06],
    [0x3ff1c00000000000, 0xbfba926d3a4ae000, 0x3d253935e85baac8],
    [0x3ff1c00000000000, 0xbfba926d3a4ae000, 0x3d253935e85baac8],
    [0x3ff1a00000000000, 0xbfb8c345d631a000, 0x3d137c294d2f5668],
    [0x3ff1a00000000000, 0xbfb8c345d631a000, 0x3d137c294d2f5668],
    [0x3ff1800000000000, 0xbfb6f0d28ae56000, 0xbd269737c93373da],
    [0x3ff1600000000000, 0xbfb51b073f062000, 0x3d1f025b61c65e57],
    [0x3ff1600000000000, 0xbfb51b073f062000, 0x3d1f025b61c65e57],
    [0x3ff1400000000000, 0xbfb341d7961be000, 0x3d2c5edaccf913df],
    [0x3ff1400000000000, 0xbfb341d7961be000, 0x3d2c5edaccf913df],
    [0x3ff1200000000000, 0xbfb16536eea38000, 0x3d147c5e768fa309],
    [0x3ff1000000000000, 0xbfaf0a30c0118000, 0x3d2d599e83368e91],
    [0x3ff1000000000000, 0xbfaf0a30c0118000, 0x3d2d599e83368e91],
    [0x3ff0e00000000000, 0xbfab42dd71198000, 0x3d1c827ae5d6704c],
    [0x3ff0e00000000000, 0xbfab42dd71198000, 0x3d1c827ae5d6704c],
    [0x3ff0c00000000000, 0xbfa77458f632c000, 0xbd2cfc4634f2a1ee],
    [0x3ff0c00000000000, 0xbfa77458f632c000, 0xbd2cfc4634f2a1ee],
    [0x3ff0a00000000000, 0xbfa39e87b9fec000, 0x3cf502b7f526feaa],
    [0x3ff0a00000000000, 0xbfa39e87b9fec000, 0x3cf502b7f526feaa],
    [0x3ff0800000000000, 0xbf9f829b0e780000, 0xbd2980267c7e09e4],
    [0x3ff0800000000000, 0xbf9f829b0e780000, 0xbd2980267c7e09e4],
    [0x3ff0600000000000, 0xbf97b91b07d58000, 0xbd288d5493faa639],
    [0x3ff0400000000000, 0xbf8fc0a8b0fc0000, 0xbcdf1e7cf6d3a69c],
    [0x3ff0400000000000, 0xbf8fc0a8b0fc0000, 0xbcdf1e7cf6d3a69c],
    [0x3ff0200000000000, 0xbf7fe02a6b100000, 0xbd19e23f0dda40e4],
    [0x3ff0200000000000, 0xbf7fe02a6b100000, 0xbd19e23f0dda40e4],
    [0x3ff0000000000000, 0x0000000000000000, 0x0000000000000000],
    [0x3ff0000000000000, 0x0000000000000000, 0x0000000000000000],
    [0x3fefc00000000000, 0x3f80101575890000, 0xbd10c76b999d2be8],
    [0x3fef800000000000, 0x3f90205658938000, 0xbd23dc5b06e2f7d2],
    [0x3fef400000000000, 0x3f98492528c90000, 0xbd2aa0ba325a0c34],
    [0x3fef000000000000, 0x3fa0415d89e74000, 0x3d0111c05cf1d753],
    [0x3feec00000000000, 0x3fa466aed42e0000, 0xbd2c167375bdfd28],
    [0x3fee800000000000, 0x3fa894aa149fc000, 0xbd197995d05a267d],
    [0x3fee400000000000, 0x3faccb73cdddc000, 0xbd1a68f247d82807],
    [0x3fee200000000000, 0x3faeea31c006c000, 0xbd0e113e4fc93b7b],
    [0x3fede00000000000, 0x3fb1973bd1466000, 0xbd25325d560d9e9b],
    [0x3feda00000000000, 0x3fb3bdf5a7d1e000, 0x3d2cc85ea5db4ed7],
    [0x3fed600000000000, 0x3fb5e95a4d97a000, 0xbd2c69063c5d1d1e],
    [0x3fed400000000000, 0x3fb700d30aeac000, 0x3cec1e8da99ded32],
    [0x3fed000000000000, 0x3fb9335e5d594000, 0x3d23115c3abd47da],
    [0x3fecc00000000000, 0x3fbb6ac88dad6000, 0xbd1390802bf768e5],
    [0x3feca00000000000, 0x3fbc885801bc4000, 0x3d2646d1c65aacd3],
    [0x3fec600000000000, 0x3fbec739830a2000, 0xbd2dc068afe645e0],
    [0x3fec400000000000, 0x3fbfe89139dbe000, 0xbd2534d64fa10afd],
    [0x3fec000000000000, 0x3fc1178e8227e000, 0x3d21ef78ce2d07f2],
    [0x3febe00000000000, 0x3fc1aa2b7e23f000, 0x3d2ca78e44389934],
    [0x3feba00000000000, 0x3fc2d1610c868000, 0x3d039d6ccb81b4a1],
    [0x3feb800000000000, 0x3fc365fcb0159000, 0x3cc62fa8234b7289],
    [0x3feb400000000000, 0x3fc4913d8333b000, 0x3d25837954fdb678],
    [0x3feb200000000000, 0x3fc527e5e4a1b000, 0x3d2633e8e5697dc7],
    [0x3feae00000000000, 0x3fc6574ebe8c1000, 0x3d19cf8b2c3c2e78],
    [0x3feac00000000000, 0x3fc6f0128b757000, 0xbd25118de59c21e1],
    [0x3feaa00000000000, 0x3fc7898d85445000, 0xbd1c661070914305],
    [0x3fea600000000000, 0x3fc8beafeb390000, 0xbd073d54aae92cd1],
    [0x3fea400000000000, 0x3fc95a5adcf70000, 0x3d07f22858a0ff6f],
    [0x3fea000000000000, 0x3fca93ed3c8ae000, 0xbd28724350562169],
    [0x3fe9e00000000000, 0x3fcb31d8575bd000, 0xbd0c358d4eace1aa],
    [0x3fe9c00000000000, 0x3fcbd087383be000, 0xbd2d4bc4595412b6],
    [0x3fe9a00000000000, 0x3fcc6ffbc6f01000, 0xbcf1ec72c5962bd2],
    [0x3fe9600000000000, 0x3fcdb13db0d49000, 0xbd2aff2af715b035],
    [0x3fe9400000000000, 0x3fce530effe71000, 0x3cc212276041f430],
    [0x3fe9200000000000, 0x3fcef5ade4dd0000, 0xbcca211565bb8e11],
    [0x3fe9000000000000, 0x3fcf991c6cb3b000, 0x3d1bcbecca0cdf30],
    [0x3fe8c00000000000, 0x3fd07138604d5800, 0x3cf89cdb16ed4e91],
    [0x3fe8a00000000000, 0x3fd0c42d67616000, 0x3d27188b163ceae9],
    [0x3fe8800000000000, 0x3fd1178e8227e800, 0xbd2c210e63a5f01c],
    [0x3fe8600000000000, 0x3fd16b5ccbacf800, 0x3d2b9acdf7a51681],
    [0x3fe8400000000000, 0x3fd1bf99635a6800, 0x3d2ca6ed5147bdb7],
    [0x3fe8200000000000, 0x3fd214456d0eb800, 0x3d0a87deba46baea],
    [0x3fe7e00000000000, 0x3fd2bef07cdc9000, 0x3d2a9cfa4a5004f4],
    [0x3fe7c00000000000, 0x3fd314f1e1d36000, 0xbd28e27ad3213cb8],
    [0x3fe7a00000000000, 0x3fd36b6776be1000, 0x3d116ecdb0f177c8],
    [0x3fe7800000000000, 0x3fd3c25277333000, 0x3d183b54b606bd5c],
    [0x3fe7600000000000, 0x3fd419b423d5e800, 0x3d08e436ec90e09d],
    [0x3fe7400000000000, 0x3fd4718dc271c800, 0xbd2f27ce0967d675],
    [0x3fe7200000000000, 0x3fd4c9e09e173000, 0xbd2e20891b0ad8a4],
    [0x3fe7000000000000, 0x3fd522ae0738a000, 0x3d2ebe708164c759],
    [0x3fe6e00000000000, 0x3fd57bf753c8d000, 0x3d1fadedee5d40ef],
    [0x3fe6c00000000000, 0x3fd5d5bddf596000, 0xbd0a0b2a08a465dc],
];

/// glibc `__exp_data.tab`: tab[2k] = tail bits of 2^(k/128), tab[2k+1] = scale bits - (k << 45).
#[rustfmt::skip]
const EXP_TAB: [u64; 256] = [
    0x0000000000000000, 0x3ff0000000000000, 0x3c9b3b4f1a88bf6e, 0x3feff63da9fb3335,
    0xbc7160139cd8dc5d, 0x3fefec9a3e778061, 0xbc905e7a108766d1, 0x3fefe315e86e7f85,
    0x3c8cd2523567f613, 0x3fefd9b0d3158574, 0xbc8bce8023f98efa, 0x3fefd06b29ddf6de,
    0x3c60f74e61e6c861, 0x3fefc74518759bc8, 0x3c90a3e45b33d399, 0x3fefbe3ecac6f383,
    0x3c979aa65d837b6d, 0x3fefb5586cf9890f, 0x3c8eb51a92fdeffc, 0x3fefac922b7247f7,
    0x3c3ebe3d702f9cd1, 0x3fefa3ec32d3d1a2, 0xbc6a033489906e0b, 0x3fef9b66affed31b,
    0xbc9556522a2fbd0e, 0x3fef9301d0125b51, 0xbc5080ef8c4eea55, 0x3fef8abdc06c31cc,
    0xbc91c923b9d5f416, 0x3fef829aaea92de0, 0x3c80d3e3e95c55af, 0x3fef7a98c8a58e51,
    0xbc801b15eaa59348, 0x3fef72b83c7d517b, 0xbc8f1ff055de323d, 0x3fef6af9388c8dea,
    0x3c8b898c3f1353bf, 0x3fef635beb6fcb75, 0xbc96d99c7611eb26, 0x3fef5be084045cd4,
    0x3c9aecf73e3a2f60, 0x3fef54873168b9aa, 0xbc8fe782cb86389d, 0x3fef4d5022fcd91d,
    0x3c8a6f4144a6c38d, 0x3fef463b88628cd6, 0x3c807a05b0e4047d, 0x3fef3f49917ddc96,
    0x3c968efde3a8a894, 0x3fef387a6e756238, 0x3c875e18f274487d, 0x3fef31ce4fb2a63f,
    0x3c80472b981fe7f2, 0x3fef2b4565e27cdd, 0xbc96b87b3f71085e, 0x3fef24dfe1f56381,
    0x3c82f7e16d09ab31, 0x3fef1e9df51fdee1, 0xbc3d219b1a6fbffa, 0x3fef187fd0dad990,
    0x3c8b3782720c0ab4, 0x3fef1285a6e4030b, 0x3c6e149289cecb8f, 0x3fef0cafa93e2f56,
    0x3c834d754db0abb6, 0x3fef06fe0a31b715, 0x3c864201e2ac744c, 0x3fef0170fc4cd831,
    0x3c8fdd395dd3f84a, 0x3feefc08b26416ff, 0xbc86a3803b8e5b04, 0x3feef6c55f929ff1,
    0xbc924aedcc4b5068, 0x3feef1a7373aa9cb, 0xbc9907f81b512d8e, 0x3feeecae6d05d866,
    0xbc71d1e83e9436d2, 0x3feee7db34e59ff7, 0xbc991919b3ce1b15, 0x3feee32dc313a8e5,
    0x3c859f48a72a4c6d, 0x3feedea64c123422, 0xbc9312607a28698a, 0x3feeda4504ac801c,
    0xbc58a78f4817895b, 0x3feed60a21f72e2a, 0xbc7c2c9b67499a1b, 0x3feed1f5d950a897,
    0x3c4363ed60c2ac11, 0x3feece086061892d, 0x3c9666093b0664ef, 0x3feeca41ed1d0057,
    0x3c6ecce1daa10379, 0x3feec6a2b5c13cd0, 0x3c93ff8e3f0f1230, 0x3feec32af0d7d3de,
    0x3c7690cebb7aafb0, 0x3feebfdad5362a27, 0x3c931dbdeb54e077, 0x3feebcb299fddd0d,
    0xbc8f94340071a38e, 0x3feeb9b2769d2ca7, 0xbc87deccdc93a349, 0x3feeb6daa2cf6642,
    0xbc78dec6bd0f385f, 0x3feeb42b569d4f82, 0xbc861246ec7b5cf6, 0x3feeb1a4ca5d920f,
    0x3c93350518fdd78e, 0x3feeaf4736b527da, 0x3c7b98b72f8a9b05, 0x3feead12d497c7fd,
    0x3c9063e1e21c5409, 0x3feeab07dd485429, 0x3c34c7855019c6ea, 0x3feea9268a5946b7,
    0x3c9432e62b64c035, 0x3feea76f15ad2148, 0xbc8ce44a6199769f, 0x3feea5e1b976dc09,
    0xbc8c33c53bef4da8, 0x3feea47eb03a5585, 0xbc845378892be9ae, 0x3feea34634ccc320,
    0xbc93cedd78565858, 0x3feea23882552225, 0x3c5710aa807e1964, 0x3feea155d44ca973,
    0xbc93b3efbf5e2228, 0x3feea09e667f3bcd, 0xbc6a12ad8734b982, 0x3feea012750bdabf,
    0xbc6367efb86da9ee, 0x3fee9fb23c651a2f, 0xbc80dc3d54e08851, 0x3fee9f7df9519484,
    0xbc781f647e5a3ecf, 0x3fee9f75e8ec5f74, 0xbc86ee4ac08b7db0, 0x3fee9f9a48a58174,
    0xbc8619321e55e68a, 0x3fee9feb564267c9, 0x3c909ccb5e09d4d3, 0x3feea0694fde5d3f,
    0xbc7b32dcb94da51d, 0x3feea11473eb0187, 0x3c94ecfd5467c06b, 0x3feea1ed0130c132,
    0x3c65ebe1abd66c55, 0x3feea2f336cf4e62, 0xbc88a1c52fb3cf42, 0x3feea427543e1a12,
    0xbc9369b6f13b3734, 0x3feea589994cce13, 0xbc805e843a19ff1e, 0x3feea71a4623c7ad,
    0xbc94d450d872576e, 0x3feea8d99b4492ed, 0x3c90ad675b0e8a00, 0x3feeaac7d98a6699,
    0x3c8db72fc1f0eab4, 0x3feeace5422aa0db, 0xbc65b6609cc5e7ff, 0x3feeaf3216b5448c,
    0x3c7bf68359f35f44, 0x3feeb1ae99157736, 0xbc93091fa71e3d83, 0x3feeb45b0b91ffc6,
    0xbc5da9b88b6c1e29, 0x3feeb737b0cdc5e5, 0xbc6c23f97c90b959, 0x3feeba44cbc8520f,
    0xbc92434322f4f9aa, 0x3feebd829fde4e50, 0xbc85ca6cd7668e4b, 0x3feec0f170ca07ba,
    0x3c71affc2b91ce27, 0x3feec49182a3f090, 0x3c6dd235e10a73bb, 0x3feec86319e32323,
    0xbc87c50422622263, 0x3feecc667b5de565, 0x3c8b1c86e3e231d5, 0x3feed09bec4a2d33,
    0xbc91bbd1d3bcbb15, 0x3feed503b23e255d, 0x3c90cc319cee31d2, 0x3feed99e1330b358,
    0x3c8469846e735ab3, 0x3feede6b5579fdbf, 0xbc82dfcd978e9db4, 0x3feee36bbfd3f37a,
    0x3c8c1a7792cb3387, 0x3feee89f995ad3ad, 0xbc907b8f4ad1d9fa, 0x3feeee07298db666,
    0xbc55c3d956dcaeba, 0x3feef3a2b84f15fb, 0xbc90a40e3da6f640, 0x3feef9728de5593a,
    0xbc68d6f438ad9334, 0x3feeff76f2fb5e47, 0xbc91eee26b588a35, 0x3fef05b030a1064a,
    0x3c74ffd70a5fddcd, 0x3fef0c1e904bc1d2, 0xbc91bdfbfa9298ac, 0x3fef12c25bd71e09,
    0x3c736eae30af0cb3, 0x3fef199bdd85529c, 0x3c8ee3325c9ffd94, 0x3fef20ab5fffd07a,
    0x3c84e08fd10959ac, 0x3fef27f12e57d14b, 0x3c63cdaf384e1a67, 0x3fef2f6d9406e7b5,
    0x3c676b2c6c921968, 0x3fef3720dcef9069, 0xbc808a1883ccb5d2, 0x3fef3f0b555dc3fa,
    0xbc8fad5d3ffffa6f, 0x3fef472d4a07897c, 0xbc900dae3875a949, 0x3fef4f87080d89f2,
    0x3c74a385a63d07a7, 0x3fef5818dcfba487, 0xbc82919e2040220f, 0x3fef60e316c98398,
    0x3c8e5a50d5c192ac, 0x3fef69e603db3285, 0x3c843a59ac016b4b, 0x3fef7321f301b460,
    0xbc82d52107b43e1f, 0x3fef7c97337b9b5f, 0xbc892ab93b470dc9, 0x3fef864614f5a129,
    0x3c74b604603a88d3, 0x3fef902ee78b3ff6, 0x3c83c5ec519d7271, 0x3fef9a51fbc74c83,
    0xbc8ff7128fd391f0, 0x3fefa4afa2a490da, 0xbc8dae98e223747d, 0x3fefaf482d8e67f1,
    0x3c8ec3bc41aa2008, 0x3fefba1bee615a27, 0x3c842b94c3a9eb32, 0x3fefc52b376bba97,
    0x3c8a64a931d185ee, 0x3fefd0765b6e4540, 0xbc8e37bae43be3ed, 0x3fefdbfdad9cbe14,
    0x3c77893b4d91cd9d, 0x3fefe7c1819e90d8, 0x3c5305c14160cc89, 0x3feff3c22b8f71f1,
];
// ---------------------------------------------------------------------------
// Tests: vectors generated with Node 26 (the reference build)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
    }

    #[test]
    fn math_matches_node() {
        let mut bad = Vec::new();
        for &(name, args, want) in MATH {
            let a: Vec<f64> = args.iter().map(|&b| f64::from_bits(b)).collect();
            let got = match name {
                "sin" => sin(a[0]),
                "cos" => cos(a[0]),
                "tan" => tan(a[0]),
                "asin" => asin(a[0]),
                "acos" => acos(a[0]),
                "atan" => atan(a[0]),
                "exp" => exp(a[0]),
                "log" => log(a[0]),
                "log2" => log2(a[0]),
                "cbrt" => cbrt(a[0]),
                "pow" => pow(a[0], a[1]),
                "atan2" => atan2(a[0], a[1]),
                "hypot" if a.len() == 2 => hypot(a[0], a[1]),
                "hypot" => hypot_n(&a),
                _ => unreachable!("{name}"),
            };
            let want = f64::from_bits(want);
            if !same(got, want) {
                bad.push(format!("{name}{a:?} = {got:e} [{:#x}], node {want:e}", got.to_bits()));
            }
        }
        assert!(bad.is_empty(), "{} mismatches:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn number_formatting_matches_node() {
        for &(bits, want) in TO_STRING {
            let x = f64::from_bits(bits);
            assert_eq!(num_to_string(x), want, "String({x:e})");
        }
        for &(bits, digits, want) in TO_FIXED {
            let x = f64::from_bits(bits);
            assert_eq!(to_fixed(x, digits), want, "({x:e}).toFixed({digits})");
        }
    }

    #[test]
    fn round_sign_and_int_conversions_match_node() {
        for &(x, want) in ROUND {
            let (x, want) = (f64::from_bits(x), f64::from_bits(want));
            assert!(same(round(x), want), "Math.round({x:e}) = {:e}, node {want:e}", round(x));
        }
        for &(x, want) in SIGN {
            let (x, want) = (f64::from_bits(x), f64::from_bits(want));
            assert!(same(sign(x), want), "Math.sign({x:e})");
        }
        for &(x, want_i, want_u) in INT32 {
            let x = f64::from_bits(x);
            assert_eq!(i32(x), want_i, "{x:e} | 0");
            assert_eq!(u32(x), want_u, "{x:e} >>> 0");
        }
    }

    #[test]
    fn min_max_follow_js() {
        assert!(same(max(0.0, -0.0), 0.0) && same(max(-0.0, 0.0), 0.0));
        assert!(same(min(0.0, -0.0), -0.0) && same(min(-0.0, 0.0), -0.0));
        assert!(max(f64::NAN, 1.0).is_nan() && min(1.0, f64::NAN).is_nan());
        assert!(max_n(&[1.0, f64::NAN, 3.0]).is_nan());
        assert_eq!(max_n(&[]), f64::NEG_INFINITY);
        assert_eq!(min_n(&[]), f64::INFINITY);
        assert_eq!(max_n(&[1.0, 3.0, 2.0]), 3.0);
        assert_eq!(min_n(&[1.0, -3.0, 2.0]), -3.0);
        assert_eq!(hypot_n(&[]), 0.0);
        assert!(same(hypot_n(&[-0.0]), 0.0));
    }

    #[test]
    fn json_round_trips_match_node() {
        for &(src, indent, want) in JSON_CASES {
            let v = json_parse(src).unwrap_or_else(|e| panic!("{src:?}: {e}"));
            assert_eq!(json_stringify(&v, indent), want, "JSON.stringify(JSON.parse({src:?}), null, {indent})");
        }
    }

    #[test]
    fn json_edge_cases() {
        let v = Json::Arr(vec![Json::Num(f64::NAN), Json::Num(f64::INFINITY), Json::Num(-0.0), Json::Num(1e21)]);
        assert_eq!(json_stringify(&v, 0), "[null,null,0,1e+21]");
        for bad in ["", "[1,]", "{'a':1}", "01", "-", "1.", ".5", "\"\t\"", "[1] x", "nul", "\"\\x\"", "{\"a\" 1}", "[1 2]"] {
            assert!(json_parse(bad).is_err(), "JSON.parse({bad:?}) should throw");
        }
        let mut o = Json::Obj(Vec::new());
        for k in ["b", "1", "a", "0", "b"] {
            o.set(k, Json::from(k));
        }
        let keys: Vec<&str> = o.as_object().unwrap().iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["0", "1", "b", "a"]);
        assert_eq!(o.get("a").and_then(Json::as_str), Some("a"));
    }

    /// (function, argument bits, Node result bits).
    #[rustfmt::skip]
    const MATH: &[(&str, &[u64], u64)] = &[
        ("sin", &[0x0000000000000000], 0x0000000000000000),
        ("sin", &[0x0000000000000002], 0x0000000000000002),
        ("sin", &[0x8000000000000000], 0x8000000000000000),
        ("sin", &[0x7feffffffffffffe], 0x3fedaa3677c6ee8a),
        ("sin", &[0x7ff0000000000000], 0x7ff8000000000000),
        ("sin", &[0xc08bc5441166b952], 0xbfd9a82131658c8d),
        ("sin", &[0xc08b127caacef3d0], 0x3fe63f168587a64a),
        ("sin", &[0x40766e495b82ee2c], 0x3fe5d80dc1a55711),
        ("sin", &[0x404b16191c9bb900], 0xbfe62c9bc0920199),
        ("sin", &[0x40625cb9bb33c8f0], 0x3fe5fae451647f0d),
        ("sin", &[0x407c06974b602a0c], 0x3fe7bd2a5ffc81cc),
        ("sin", &[0x3fe3408e9ecb88e0], 0x3fe21c91afb8e877),
        ("sin", &[0x3fe35f3623ab10c4], 0x3fe235cef6f1708c),
        ("sin", &[0x3fd92ab213f76718], 0x3fd885ef5dff51e8),
        ("sin", &[0xbc655e79bd9689ef], 0xbc655e79bd9689ef),
        ("cos", &[0x0000000000000000], 0x3ff0000000000000),
        ("cos", &[0x0000000000000002], 0x3ff0000000000000),
        ("cos", &[0x8000000000000000], 0x3ff0000000000000),
        ("cos", &[0x7feffffffffffffe], 0x3fd7ffdfb4c5308f),
        ("cos", &[0x7ff0000000000000], 0x7ff8000000000000),
        ("cos", &[0xc07ee19da071d5cd], 0xbfe49c8d9965b64f),
        ("cos", &[0xc07d99a910dcf212], 0xbfe6d2b2eabfdbe4),
        ("cos", &[0x407b59e48e6c82a4], 0xbfe2f3e3b4f0a51a),
        ("cos", &[0xc08d8641ee49de3e], 0xbfe56cf0612b8337),
        ("cos", &[0x4084a46d2840ac4c], 0x3fe5dbafed032326),
        ("cos", &[0x40718afa78fc4e18], 0xbfddea86b04c43fb),
        ("cos", &[0x3fe3408e9ecb88e0], 0x3fea61992f84ce0c),
        ("cos", &[0x3fe35f3623ab10c4], 0x3fea50337e852262),
        ("cos", &[0x3fd92ab213f76718], 0x3fed8ec0b3364521),
        ("cos", &[0xbc655e79bd9689ef], 0x3ff0000000000000),
        ("tan", &[0x0000000000000000], 0x0000000000000000),
        ("tan", &[0x0000000000000002], 0x0000000000000002),
        ("tan", &[0x8000000000000000], 0x8000000000000000),
        ("tan", &[0x7feffffffffffffe], 0x4003c6e9970f78b8),
        ("tan", &[0x7ff0000000000000], 0x7ff8000000000000),
        ("tan", &[0x4082c1f71710a05e], 0x3fca23f900197ceb),
        ("tan", &[0xc089f2601c31aed0], 0xbff4dbe504026a51),
        ("tan", &[0x40857b42d1878e8e], 0xbfe5f278367138f2),
        ("tan", &[0x408a5718b695e27a], 0x3ff5eb29943c8995),
        ("tan", &[0xc08998210a0e7007], 0x3ff5e3171f97bb42),
        ("tan", &[0x407bdb80cc4691e0], 0xbfda19634fcc6345),
        ("tan", &[0x3fe3408e9ecb88e0], 0x3fe5f81457c28f4f),
        ("tan", &[0x3fe35f3623ab10c4], 0x3fe6254c68842748),
        ("tan", &[0x3fd92ab213f76718], 0x3fda8cafa996f404),
        ("tan", &[0xbc655e79bd9689ef], 0xbc655e79bd9689ef),
        ("asin", &[0x0000000000000000], 0x0000000000000000),
        ("asin", &[0x0000000000000002], 0x0000000000000002),
        ("asin", &[0x8000000000000000], 0x8000000000000000),
        ("asin", &[0x7feffffffffffffe], 0x7ff8000000000000),
        ("asin", &[0x7ff0000000000000], 0x7ff8000000000000),
        ("asin", &[0x3fd503caef8d5000], 0x3fd5697b2fb80e8f),
        ("asin", &[0x3fde063e203dd000], 0x3fdf406a181e0c37),
        ("asin", &[0x3fe455e0547b1800], 0x3fe60949d75bd2cc),
        ("asin", &[0x3fdb960747497000], 0x3fdc854d9420ed36),
        ("asin", &[0x3fdf61fcd08f2d80], 0x3fe06661d7636b8d),
        ("asin", &[0xbfe37715fce77870], 0xbfe4ecc0904b9c44),
        ("asin", &[0x3fd95053e4854400], 0x3fda066e151da523),
        ("asin", &[0x3fd06102e4808d22], 0x3fd0902f9d202ea8),
        ("asin", &[0x07c03fbabd959031], 0x07c03fbabd959031),
        ("asin", &[0x81b2228126d2d7ad], 0x81b2228126d2d7ad),
        ("acos", &[0x0000000000000000], 0x3ff921fb54442d18),
        ("acos", &[0x0000000000000002], 0x3ff921fb54442d18),
        ("acos", &[0x8000000000000000], 0x3ff921fb54442d18),
        ("acos", &[0x7feffffffffffffe], 0x7ff8000000000000),
        ("acos", &[0x7ff0000000000000], 0x7ff8000000000000),
        ("acos", &[0x3fdb41e2af57e800], 0x3ff217efe122a80b),
        ("acos", &[0xbfe32b28d8709000], 0x4001b45ea2352d96),
        ("acos", &[0x3fe3380092c95400], 0x3feda665e1b4052c),
        ("acos", &[0x3fed197e7c7046d0], 0x3fdb7587078d46b9),
        ("acos", &[0x3fe2e44049157480], 0x3fee0ea627877aca),
        ("acos", &[0x3fe0843b9d1bbe50], 0x3ff0748e83df7082),
        ("acos", &[0x3fd95053e4854400], 0x3ff2a05fcefcc3d0),
        ("acos", &[0x3fd06102e4808d22], 0x3ff4fdef6cfc216e),
        ("acos", &[0x07c03fbabd959031], 0x3ff921fb54442d18),
        ("acos", &[0x81b2228126d2d7ad], 0x3ff921fb54442d18),
        ("atan", &[0x0000000000000000], 0x0000000000000000),
        ("atan", &[0x0000000000000002], 0x0000000000000002),
        ("atan", &[0x8000000000000000], 0x8000000000000000),
        ("atan", &[0x7feffffffffffffe], 0x3ff921fb54442d18),
        ("atan", &[0x7ff0000000000000], 0x3ff921fb54442d18),
        ("atan", &[0x3fdb0663be8ec000], 0x3fd99241adfc24d1),
        ("atan", &[0xc006c8a78229cd00], 0xbff3bada2bcc9b35),
        ("atan", &[0x401b27256c76a800], 0x3ff6cae4a6c94abb),
        ("atan", &[0xc011d15c80b756ca], 0xbff59973007a562f),
        ("atan", &[0xbfd8e59087ff9160], 0xbfd7be6d8b19e74e),
        ("atan", &[0xc00fbc3eca7f9268], 0xbff52e83f68116c2),
        ("atan", &[0x4088a8ada3def7a2], 0x3ff91cca7aa07566),
        ("atan", &[0xc01705f298d9bdca], 0xbff66162cc83db4b),
        ("atan", &[0x3fef51d72acee942], 0x3fe8c9f844c5955c),
        ("atan", &[0x8fdbb919d696929e], 0x8fdbb919d696929e),
        ("exp", &[0x0000000000000000], 0x3ff0000000000000),
        ("exp", &[0x0000000000000002], 0x3ff0000000000000),
        ("exp", &[0x8000000000000000], 0x3ff0000000000000),
        ("exp", &[0x7feffffffffffffe], 0x7ff0000000000000),
        ("exp", &[0x7ff0000000000000], 0x7ff0000000000000),
        ("exp", &[0x407849d8bde2f408], 0x62f92b1217a2f02e),
        ("exp", &[0x408575c0537c413a], 0x7dda76cf7107caf8),
        ("exp", &[0x40716f8be065a248], 0x59162d67152bc07e),
        ("exp", &[0x404f570e231ddc40], 0x459587c1f705a722),
        ("exp", &[0x406b6b7e67b147e0], 0x53b623204a54cf25),
        ("exp", &[0xc0517152ff1353d8], 0x39a44858525102aa),
        ("exp", &[0x40192a140afd0814], 0x4080ddf08a01a213),
        ("exp", &[0x3fcadfbbe23ad1b8], 0x3ff3bce82bd2ec83),
        ("exp", &[0xbfe2e13279302a44], 0x3fe1bd18544ccc7d),
        ("exp", &[0xa4ee534148e0bc2d], 0x3ff0000000000000),
        ("log", &[0x0000000000000000], 0xfff0000000000000),
        ("log", &[0x0000000000000002], 0xc0873df9b3adb335),
        ("log", &[0x8000000000000000], 0xfff0000000000000),
        ("log", &[0x7feffffffffffffe], 0x40862e42fefa39ef),
        ("log", &[0x7ff0000000000000], 0x7ff0000000000000),
        ("log", &[0x40661f87659bd258], 0x4014b44aca6767a6),
        ("log", &[0x3fe4c19a653e9cef], 0xbfdbb46f8011d2d1),
        ("log", &[0x3fd717cf80c75c44], 0xbff04f4534b3f1f4),
        ("log", &[0x3fe5d3013cd6835d], 0xbfd87e65eef15dd7),
        ("log", &[0x3ffd639c98058600], 0x3fe37506aef5ba7a),
        ("log", &[0x3fdb2fa72ac9c936], 0xbfeb65ca70aee7e6),
        ("log", &[0x03985cc726ed2461], 0xc084e9471d2cd08e),
        ("log", &[0xad24de4231bce9d7], 0x7ff8000000000000),
        ("log2", &[0x0000000000000000], 0xfff0000000000000),
        ("log2", &[0x0000000000000002], 0xc090c40000000000),
        ("log2", &[0x8000000000000000], 0xfff0000000000000),
        ("log2", &[0x7feffffffffffffe], 0x4090000000000000),
        ("log2", &[0x7ff0000000000000], 0x7ff0000000000000),
        ("log2", &[0x40792303bf864704], 0x40214daf4150aa7d),
        ("log2", &[0x404c7046bc90f4c0], 0x401751b130dc94e2),
        ("log2", &[0x40860e106cceb3da], 0x4022ed123e342ce8),
        ("log2", &[0x4066e936e6dde328], 0x401e12663dd89a54),
        ("log2", &[0x4084fb7335a87da8], 0x4022c83db846679c),
        ("log2", &[0x40228c5c41863800], 0x4009b4a9649c891b),
        ("log2", &[0x3ffd639c98058600], 0x3fec121a069c2af5),
        ("log2", &[0x3fdb2fa72ac9c936], 0xbff3c3616e4f5b5c),
        ("log2", &[0x03985cc726ed2461], 0xc08e2b25b6abb71f),
        ("log2", &[0xad24de4231bce9d7], 0x7ff8000000000000),
        ("cbrt", &[0x0000000000000000], 0x0000000000000000),
        ("cbrt", &[0x0000000000000002], 0x299428a2f98d728b),
        ("cbrt", &[0x8000000000000000], 0x8000000000000000),
        ("cbrt", &[0x7feffffffffffffe], 0x554428a2f98d728a),
        ("cbrt", &[0x7ff0000000000000], 0x7ff0000000000000),
        ("cbrt", &[0x408f16a423c11cf4], 0x4023f7295a502a5a),
        ("cbrt", &[0x402379172e1899a2], 0x4001152ed7a47414),
        ("cbrt", &[0x3fdcb587ca350db6], 0x3fe87efede4f5053),
        ("cbrt", &[0x2121850e6c27490e], 0x35aa2da9c60af939),
        ("cbrt", &[0x4fe2ab39faad4eff], 0x4540d822f35cd98e),
        ("cbrt", &[0x3fefffede01a26ce], 0x3feffff9f55ce8ef),
        ("pow", &[0x0000000000000000, 0x0000000000000000], 0x3ff0000000000000),
        ("pow", &[0x0000000000000000, 0x3fe0000000000000], 0x0000000000000000),
        ("pow", &[0x0000000000000000, 0x01a56e1fc2f8f359], 0x0000000000000000),
        ("pow", &[0x0000000000000000, 0x400921fb54442d18], 0x0000000000000000),
        ("pow", &[0x0000000000000000, 0x3fc999999999999a], 0x0000000000000000),
        ("pow", &[0x0000000000000000, 0xc087491eb851eb85], 0x7ff0000000000000),
        ("pow", &[0x0000000000000000, 0x3ff0000000000001], 0x0000000000000000),
        ("pow", &[0x0000000000000000, 0x4410000000000000], 0x0000000000000000),
        ("pow", &[0x0000000000000000, 0xbff8000000000000], 0x7ff0000000000000),
        ("pow", &[0x8000000000000000, 0x0000000000000000], 0x3ff0000000000000),
        ("pow", &[0x8000000000000000, 0x3fe0000000000000], 0x0000000000000000),
        ("pow", &[0x8000000000000000, 0x01a56e1fc2f8f359], 0x0000000000000000),
        ("pow", &[0x3bc79ca10c924223, 0x3fef333333333333], 0x3be2aab2ea7803f2),
        ("pow", &[0x3fef333333333333, 0x3fefffffffffffff], 0x3fef333333333333),
        ("pow", &[0x3fd50374457c4186, 0x4003333333333333], 0x3fb1ad433ad53bf8),
        ("pow", &[0x3fd64944e6e61778, 0x3ffccccccccccccd], 0x3fc32ab7c93ff32a),
        ("pow", &[0x3fb48f92473991e0, 0x3ff6666666666666], 0x3f9dfe3931e6557b),
        ("pow", &[0x3f935b374b964d00, 0x3fe3d70a3d70a3d7], 0x3fb5dc98aa5b7838),
        ("pow", &[0x3fdc30ca1b8d5b2a, 0x3ff4cccccccccccd], 0x3fd60b254ef26285),
        ("pow", &[0x3fc39d79acbeef6c, 0x3ff8000000000000], 0x3faeb6e300444fc7),
        ("pow", &[0x3fe47ef8e559c50b, 0x4008000000000000], 0x3fd0d108423b5874),
        ("pow", &[0x3fd46e8cda3c5494, 0x4020000000000000], 0x3f1c490385d9af36),
        ("pow", &[0x3fd5a3311d870c46, 0x3ff999999999999a], 0x3fc69386de956008),
        ("pow", &[0x3fda24a7c616dd7a, 0x4003333333333333], 0x3fbddbc89ba45d4b),
        ("pow", &[0x3fdff315254f916e, 0x3ff999999999999a], 0x3fd50f133e0e45e2),
        ("pow", &[0x4000000000000000, 0xc017c5c4755fccaa], 0x3f90a4ade84d118a),
        ("pow", &[0x404ed13245d7315f, 0x3fe1f166caa0b510], 0x40242a72ddbf2ae5),
        ("pow", &[0x3ff6f7c857d3c28d, 0x408b90db2ce4a2b4], 0x5cb0aefce9ed925a),
        ("pow", &[0x8821341b001c85d5, 0xbfeb90a1855d6188], 0x7ff8000000000000),
        ("pow", &[0x2d35e583a0d44a22, 0x776aa65e4eab7f09], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0x0000000000000000], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0x3fe0000000000000], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0x01a56e1fc2f8f359], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0x400921fb54442d18], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0x3fc999999999999a], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0xc087491eb851eb85], 0x400921fb54442d18),
        ("atan2", &[0x0000000000000000, 0x3ff0000000000001], 0x0000000000000000),
        ("atan2", &[0x0000000000000000, 0x4410000000000000], 0x0000000000000000),
        ("atan2", &[0x408236471f7a45f8, 0xc06a67dbbdcf749c], 0x3ffeb2595b6a90cb),
        ("atan2", &[0x406b94fd563372e0, 0xc083b948ac874160], 0x40067131f883d928),
        ("atan2", &[0xc08ec8e47c2598dd, 0x40771a3feb947b0c], 0xbff363a43602a5be),
        ("atan2", &[0x405a675f59045e50, 0x406fe6f362e8aef0], 0x3fd91c8b1d26c5cf),
        ("atan2", &[0x40781aad1edd6e3c, 0x408cae45b4b5656e], 0x3fd975bdaf4d5d90),
        ("atan2", &[0x4060cba16c17a218, 0xc085ca5b4c631eca], 0x40079c2031d8609f),
        ("atan2", &[0xbfe77a1a64e52fd0, 0x3fe2bf3564fbd858], 0xbfecb3ddc6d82422),
        ("atan2", &[0x95821e71fdeb310a, 0x4f4919208e69bbb2], 0x862719fdacb6ef49),
        ("hypot", &[0x0000000000000000, 0xbff0000000000000], 0x3ff0000000000000),
        ("hypot", &[0xfff0000000000000, 0x7ff8000000000000], 0x7ff0000000000000),
        ("hypot", &[0x01a56e1fc2f8f359, 0x4010000000000000], 0x4010000000000000),
        ("hypot", &[0x0000000000000000, 0x7ff8000000000000], 0x7ff8000000000000),
        ("hypot", &[0x4008000000000000, 0x4008000000000000], 0x4010f876ccdf6cda),
        ("hypot", &[0x4008000000000000, 0x4008000000000000], 0x4010f876ccdf6cda),
        ("hypot", &[0x01a56e1fc2f8f359, 0x01a56e1fc2f8f359], 0x01ae4e8d12762226),
        ("hypot", &[0x01a56e1fc2f8f359, 0x01a56e1fc2f8f359], 0x01ae4e8d12762226),
        ("hypot", &[0x408cdbe630c35062, 0x40720d697f791a1c], 0x408e3cd3f2115264),
        ("hypot", &[0xc06a3cb203f272f4, 0xc07be3c17e60c382], 0x407ed228c2d2b3b7),
        ("hypot", &[0x8000000000000000, 0x8000000000000000, 0x7ff8000000000000], 0x7ff8000000000000),
        ("hypot", &[0x7e37e43c8800759c, 0x4008000000000000, 0x8000000000000000], 0x7e37e43c8800759c),
        ("hypot", &[0x7e37e43c8800759c, 0x8000000000000000, 0x4008000000000000], 0x7e37e43c8800759c),
        ("hypot", &[0xbff0000000000000, 0x3ff0000000000000, 0x4008000000000000], 0x400a887293fd6f35),
        ("hypot", &[0x0000000000000001, 0x7ff8000000000000, 0xfff0000000000000], 0x7ff0000000000000),
        ("hypot", &[0x407716e63aed4038, 0xc08aeef9e8b3e414, 0xc079ac567790f47c], 0x408ffde3a4627217),
        ("hypot", &[0xc08a7127527fbe4b, 0xc08baee5f8a5e3c0, 0x4074953b880e7a44], 0x4093d21eb2249de5),
        ("hypot", &[0x4008000000000000, 0xbff0000000000000, 0x0000000000000001, 0x4008000000000000, 0x8000000000000000], 0x40116f8334644df8),
        ("hypot", &[0x3ff0000000000000, 0xfff0000000000000, 0x4008000000000000, 0x7ff8000000000000, 0xfff0000000000000], 0x7ff0000000000000),
        ("hypot", &[0x0000000000000000, 0x3ff0000000000000, 0x7ff0000000000000, 0x7ff8000000000000, 0x4010000000000000], 0x7ff0000000000000),
        ("hypot", &[0x7ff8000000000000, 0x7e37e43c8800759c, 0xfff0000000000000, 0x7ff8000000000000, 0x4010000000000000], 0x7ff0000000000000),
        ("hypot", &[0xbff0000000000000, 0xbff0000000000000, 0x4008000000000000, 0x0000000000000000, 0x01a56e1fc2f8f359], 0x400a887293fd6f35),
        ("hypot", &[0xc07d3731ce95903c, 0x4042ee05ca56da40, 0x408468fde029c362, 0x40604d3c30d81920, 0x40843583f67914fc], 0x4090403f3269d22c),
        ("hypot", &[0xc060e13109104a84, 0x40550b4d58086ea0, 0x40818c4dde93248c, 0x405261b531663bd0, 0x4089bb43ad30d0a4], 0x408f9fa39a1bc13f),
        ("sin", &[0x4480f0cf064dd592], 0xbfeb453ab76bf397),
        ("cos", &[0x4480f0cf064dd592], 0x3fe0be2cef01c8f4),
        ("tan", &[0x4480f0cf064dd592], 0xbffa0f79c1b6b257),
        ("sin", &[0x7fe0000000000000], 0x3fe205248cbdb760),
        ("cos", &[0x7fe0000000000000], 0xbfea719f26c232be),
        ("tan", &[0x7fe0000000000000], 0xbfe5ce6b4c0d02a3),
        ("sin", &[0x7e37e43c8800759c], 0xbfea2c16b010e385),
        ("cos", &[0x7e37e43c8800759c], 0xbfe2699022adc4c1),
        ("tan", &[0x7e37e43c8800759c], 0x3ff6be411f37ac77),
        ("sin", &[0x4202a05f20000000], 0xbfdf334c7896a4e3),
        ("cos", &[0x4202a05f20000000], 0x3febf098901c931a),
        ("tan", &[0x4202a05f20000000], 0xbfe1de000f443f50),
        ("sin", &[0x7506ac5b262ca1ff], 0x3ff0000000000000),
        ("cos", &[0x7506ac5b262ca1ff], 0xbc214ae72e6ba22f),
        ("tan", &[0x7506ac5b262ca1ff], 0xc3bd9ba9a7975636),
        ("sin", &[0x7506ac5b262ca1ff], 0x3ff0000000000000),
        ("cos", &[0x7506ac5b262ca1ff], 0xbc214ae72e6ba22f),
        ("tan", &[0x7506ac5b262ca1ff], 0xc3bd9ba9a7975636),
        ("sin", &[0x412921fb33333333], 0xbfb0858be515492b),
        ("cos", &[0x412921fb33333333], 0x3fefeeebfee47670),
        ("tan", &[0x412921fb33333333], 0xbfb08e61e2a59125),
        ("sin", &[0x412921fb54442d18], 0xbdc1a62633145c07),
        ("cos", &[0x412921fb54442d18], 0x3ff0000000000000),
        ("tan", &[0x412921fb54442d18], 0xbdc1a62633145c07),
        ("pow", &[0x7ff8000000000000, 0x0000000000000000], 0x3ff0000000000000),
        ("pow", &[0x3ff0000000000000, 0x7ff8000000000000], 0x7ff8000000000000),
        ("pow", &[0x3ff0000000000000, 0x7ff0000000000000], 0x7ff8000000000000),
        ("pow", &[0xbff0000000000000, 0xfff0000000000000], 0x7ff8000000000000),
        ("pow", &[0xfff0000000000000, 0x3fe0000000000000], 0x7ff0000000000000),
        ("pow", &[0x7ff0000000000000, 0x3fe0000000000000], 0x7ff0000000000000),
        ("pow", &[0x8000000000000000, 0x3fe0000000000000], 0x0000000000000000),
        ("pow", &[0xc020000000000000, 0x3fd5555555555555], 0x7ff8000000000000),
        ("pow", &[0x8000000000000000, 0xc008000000000000], 0xfff0000000000000),
        ("pow", &[0x8000000000000000, 0xc000000000000000], 0x7ff0000000000000),
        ("pow", &[0x0000000000000000, 0xbff0000000000000], 0x7ff0000000000000),
        ("pow", &[0xc000000000000000, 0x4008000000000000], 0xc020000000000000),
        ("pow", &[0xc000000000000000, 0x3fe0000000000000], 0x7ff8000000000000),
        ("pow", &[0x4010000000000000, 0x3fe0000000000000], 0x4000000000000000),
        ("pow", &[0x4008000000000000, 0x4000000000000000], 0x4022000000000000),
        ("pow", &[0x3fb999999999999a, 0x4000000000000000], 0x3f847ae147ae147c),
        ("pow", &[0xfff0000000000000, 0x4008000000000000], 0xfff0000000000000),
        ("pow", &[0xfff0000000000000, 0xc008000000000000], 0x8000000000000000),
        ("pow", &[0x7ff0000000000000, 0xbff0000000000000], 0x0000000000000000),
        ("pow", &[0x3fe0000000000000, 0x7ff0000000000000], 0x0000000000000000),
        ("pow", &[0x4000000000000000, 0xfff0000000000000], 0x0000000000000000),
        ("pow", &[0x4000000000000000, 0x4090000000000000], 0x7ff0000000000000),
        ("pow", &[0x4000000000000000, 0xc090c80000000000], 0x0000000000000001),
        ("pow", &[0x4000000000000000, 0xc090cc0000000000], 0x0000000000000000),
        ("pow", &[0x4024000000000000, 0x4073400000000000], 0x7fe1ccf385ebc8a0),
        ("pow", &[0x4024000000000000, 0xc074300000000000], 0x0000000000000002),
        ("pow", &[0x3fe6666666666666, 0x3ff6666666666666], 0x3fe36bf482a78341),
        ("pow", &[0x4000000000000000, 0xc00d99999999999a], 0x3fb3b2c47bff8328),
        ("pow", &[0x3feff7ced916872b, 0x412e848000000000], 0x0000000000000000),
        ("pow", &[0x3ff000001ad7f29b, 0x41cdcd6500000000], 0x48f349445c228792),
        ("atan2", &[0x0000000000000000, 0x8000000000000000], 0x400921fb54442d18),
        ("atan2", &[0x8000000000000000, 0x8000000000000000], 0xc00921fb54442d18),
        ("atan2", &[0x0000000000000000, 0x0000000000000000], 0x0000000000000000),
        ("atan2", &[0x8000000000000000, 0x0000000000000000], 0x8000000000000000),
        ("atan2", &[0x3ff0000000000000, 0x0000000000000000], 0x3ff921fb54442d18),
        ("atan2", &[0xbff0000000000000, 0x8000000000000000], 0xbff921fb54442d18),
        ("atan2", &[0x7ff0000000000000, 0x7ff0000000000000], 0x3fe921fb54442d18),
        ("atan2", &[0xfff0000000000000, 0xfff0000000000000], 0xc002d97c7f3321d2),
        ("atan2", &[0x3ff0000000000000, 0xfff0000000000000], 0x400921fb54442d18),
        ("atan2", &[0xbff0000000000000, 0x7ff0000000000000], 0x8000000000000000),
        ("atan2", &[0x7e37e43c8800759c, 0x01a56e1fc2f8f359], 0x3ff921fb54442d18),
        ("atan2", &[0x01a56e1fc2f8f359, 0xfe37e43c8800759c], 0x400921fb54442d18),
    ];

    #[rustfmt::skip]
    const TO_STRING: &[(u64, &str)] = &[
        (0x0000000000000000, "0"),
        (0x8000000000000000, "0"),
        (0x7ff8000000000000, "NaN"),
        (0x7ff0000000000000, "Infinity"),
        (0xfff0000000000000, "-Infinity"),
        (0x444b1ae4d6e2ef50, "1e+21"),
        (0x444b1ae4d6e2ef4f, "999999999999999900000"),
        (0x3e7ad7f29abcaf48, "1e-7"),
        (0x3e8421f5f40d8376, "1.5e-7"),
        (0x3eb0c6f7a0b5ed8d, "0.000001"),
        (0x3eb4b3fd5942cd96, "0.000001234"),
        (0x3c36b082c2148b8e, "1.23e-18"),
        (0xbe7ad7f29abcaf48, "-1e-7"),
        (0x3fb999999999999a, "0.1"),
        (0x3fd3333333333334, "0.30000000000000004"),
        (0x3fd5555555555555, "0.3333333333333333"),
        (0xbfe5555555555555, "-0.6666666666666666"),
        (0x4059000000000000, "100"),
        (0x54b249ad2594c37d, "1e+100"),
        (0x441ac53a7e04bcda, "123456789012345680000"),
        (0x4340000000000000, "9007199254740992"),
        (0x4340000000000001, "9007199254740994"),
        (0x0000000000000001, "5e-324"),
        (0x0010000000000000, "2.2250738585072014e-308"),
        (0x7fefffffffffffff, "1.7976931348623157e+308"),
        (0xbff8000000000000, "-1.5"),
        (0x4011666666666666, "4.35"),
        (0x430c6bf526340004, "1000000000000000.5"),
        (0x3eb0c6f7a0b5ed8d, "0.000001"),
        (0x00001f4b537320e3, "1.7e-310"),
        (0xc30527b4c8223ec2, "-744328989525976.2"),
        (0x4303f6abccf54a12, "702405286996290.2"),
        (0xc2e6b3ad30fd09c4, "-199687685007438.12"),
        (0xc2d81df8f3ea5c28, "-106068039412080.62"),
        (0x431e40159fdb26d1, "2128677730437556.2"),
    ];

    #[rustfmt::skip]
    const TO_FIXED: &[(u64, usize, &str)] = &[
        (0x3fc0000000000000, 2, "0.13"),
        (0x4004000000000000, 0, "3"),
        (0xc004000000000000, 0, "-3"),
        (0x3fe0000000000000, 0, "1"),
        (0xbfe0000000000000, 0, "-1"),
        (0x3ff8000000000000, 0, "2"),
        (0x3ff0147ae147ae14, 2, "1.00"),
        (0x3ff7333333333333, 1, "1.4"),
        (0x4020b0a3d70a3d71, 2, "8.35"),
        (0x3ff4147ae147ae14, 2, "1.25"),
        (0x40247851eb851eb8, 2, "10.23"),
        (0xbf1a36e2eb1c432d, 2, "-0.00"),
        (0x8000000000000000, 2, "0.00"),
        (0x0000000000000000, 0, "0"),
        (0x444b1ae4d6e2ef50, 2, "1e+21"),
        (0xc44b1ae4d6e2ef50, 0, "-1e+21"),
        (0x408f3ffef9db22d1, 3, "1000.000"),
        (0x430c6bf526340004, 0, "1000000000000001"),
        (0x405edd2f1a9fbe77, 10, "123.4560000000"),
        (0x3eb0c6f7a0b5ed8d, 7, "0.0000010"),
        (0x7ff8000000000000, 2, "NaN"),
        (0x7ff0000000000000, 2, "Infinity"),
        (0xfff0000000000000, 0, "-Infinity"),
        (0xfe41eb2d66005835, 2, "-1.5e+300"),
        (0x4011666666666666, 1, "4.3"),
        (0x3fa70a3d70a3d70a, 2, "0.04"),
        (0x40934a456d5cfaad, 4, "1234.5678"),
        (0x4450000000000000, 2, "1.1805916207174113e+21"),
        (0x0000000000000001, 20, "0.00000000000000000000"),
        (0x3fb999999999999a, 20, "0.10000000000000000555"),
        (0xbfd3333333333333, 3, "-0.300"),
        (0x4058ffae147ae148, 2, "100.00"),
        (0x3f40624dd2f1a9fc, 3, "0.001"),
        (0x3fd5555555555555, 4, "0.3333"),
        (0xc05ee00000000000, 0, "-124"),
    ];

    #[rustfmt::skip]
    const ROUND: &[(u64, u64)] = &[
        (0xbfe0000000000000, 0x8000000000000000),
        (0x3fdfffffffffffff, 0x0000000000000000),
        (0x4320000000000001, 0x4320000000000002),
        (0xc320000000000001, 0xc320000000000000),
        (0x4330000000000000, 0x4330000000000000),
        (0xc004000000000000, 0xc000000000000000),
        (0x4004000000000000, 0x4008000000000000),
        (0x8000000000000000, 0x8000000000000000),
        (0x0000000000000000, 0x0000000000000000),
        (0x7ff8000000000000, 0x7ff8000000000000),
        (0x7ff0000000000000, 0x7ff0000000000000),
        (0xfff0000000000000, 0xfff0000000000000),
        (0xbff8000000000000, 0xbff0000000000000),
        (0x3fe0000000000000, 0x3ff0000000000000),
        (0xbfd999999999999a, 0x8000000000000000),
        (0x7e37e43c8800759c, 0x7e37e43c8800759c),
        (0xbfe0000000000001, 0xbff0000000000000),
        (0x432fffffffffffff, 0x4330000000000000),
    ];

    #[rustfmt::skip]
    const SIGN: &[(u64, u64)] = &[
        (0x8000000000000000, 0x8000000000000000),
        (0x0000000000000000, 0x0000000000000000),
        (0x7ff8000000000000, 0x7ff8000000000000),
        (0xc008000000000000, 0xbff0000000000000),
        (0x0000000000000001, 0x3ff0000000000000),
        (0x7ff0000000000000, 0x3ff0000000000000),
        (0xfff0000000000000, 0xbff0000000000000),
    ];

    #[rustfmt::skip]
    const INT32: &[(u64, i32, u32)] = &[
        (0x41e0000000000000, -2147483648, 2147483648),
        (0x41f0000000500000, 5, 5),
        (0xbff0000000000000, -1, 4294967295),
        (0x4415af1d78b58c40, 1661992960, 1661992960),
        (0xc415af1d78b58c40, -1661992960, 2632974336),
        (0x7ff8000000000000, 0, 0),
        (0x7ff0000000000000, 0, 0),
        (0xfff0000000000000, 0, 0),
        (0xc1e0000000200000, 2147483647, 2147483647),
        (0x41effffffffccccd, -1, 4294967295),
        (0xbfeccccccccccccd, 0, 0),
        (0x7fefffffffffffff, 0, 0),
        (0x4340000000000001, 2, 2),
        (0xc340000000000000, 0, 0),
        (0x405eff5c28f5c28f, 123, 123),
        (0xc05eff5c28f5c28f, -123, 4294967173),
        (0x41dfffffffe00000, 2147483647, 2147483647),
        (0x41e65a0bc0000000, -1294967296, 3000000000),
        (0xc1e65a0bc0000000, 1294967296, 1294967296),
        (0x0000000000000001, 0, 0),
    ];

    #[rustfmt::skip]
    const JSON_CASES: &[(&str, usize, &str)] = &[
        ("{\"b\":1,\"2\":0,\"a\":2,\"1\":3}", 0, "{\"1\":3,\"2\":0,\"b\":1,\"a\":2}"),
        ("{\"a\":1,\"b\":2,\"a\":3}", 0, "{\"a\":3,\"b\":2}"),
        ("{\"x\":{\"10\":1,\"9\":2,\"y\":[]},\"e\":{},\"l\":[1,[2,{}],[]]}", 2, "{\n  \"x\": {\n    \"9\": 2,\n    \"10\": 1,\n    \"y\": []\n  },\n  \"e\": {},\n  \"l\": [\n    1,\n    [\n      2,\n      {}\n    ],\n    []\n  ]\n}"),
        ("[\"\\u0000\\u001f\\\"\\\\\\b\\f\\n\\r\\t\\/é\\ud83d\\ude00\\u2028\"]", 0, "[\"\\u0000\\u001f\\\"\\\\\\b\\f\\n\\r\\t/é😀\u{2028}\"]"),
        ("[1e21,1e-7,-0,0.1,5e-324,123456789012345680000,1E2,-1.5e-300,1e400]", 0, "[1e+21,1e-7,0,0.1,5e-324,123456789012345680000,100,-1.5e-300,null]"),
        ("{\"k\":[true,false,null,{\"z\":\"s\"}]}", 12, "{\n          \"k\": [\n                    true,\n                    false,\n                    null,\n                    {\n                              \"z\": \"s\"\n                    }\n          ]\n}"),
        (" { \"s\" : [ 1 , 2 ] , \"4294967295\":1, \"4294967294\":2, \"01\":3, \"-1\":4 } ", 1, "{\n \"4294967294\": 2,\n \"s\": [\n  1,\n  2\n ],\n \"4294967295\": 1,\n \"01\": 3,\n \"-1\": 4\n}"),
    ];
}
