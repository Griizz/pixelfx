#![allow(dead_code)]
mod pixelfx;
mod reference;

const W: i32 = 640;
const H: i32 = 360;
const COLORS: [u32; 4] = [0xff2a8aff, 0xffff8a2a, 0xff40ff60, 0xffe040ff];

struct Lcg(u64);
impl Lcg { fn f(&mut self) -> f64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 11) as f64 / (1u64 << 53) as f64 } }

/// Keeps `n` blasts of `radius` alive in the middle 360x360 cells, 60 Hz, `frames` measured frames.
fn run(n: usize, radius: f64, frames: usize, check: bool, wild: bool, threads: usize) {
    let (mut a, mut b) = (reference::Scene::new(W, H), pixelfx::Scene::new(W, H));
    b.threads = threads; print!("threads {threads:2}  ");
    let mut r = Lcg(7);
    let per_frame = n as f64 / (1.6 * 60.0);
    let (mut acc, mut seed) = (0.0, 0u32);
    let (mut ta, mut tb) = ([0.0f64; 3], [0.0f64; 3]);
    let (mut worst_a, mut worst_b, mut diff) = (0.0f64, 0.0f64, 0usize); let (mut maxd, mut total, mut over2) = (0u8, 0usize, 0usize);
    let warm = 120;
    for f in 0..warm + frames {
        acc += per_frame;
        while acc >= 1.0 {
            acc -= 1.0; seed += 1;
            let (x, y, c) = if wild { (-40.0 + r.f() * 720.0, -40.0 + r.f() * 440.0, COLORS[seed as usize % 4]) } else { (140.0 + r.f() * 360.0, r.f() * 360.0, COLORS[seed as usize % 4]) };
            let radius = if wild { 2.0 + r.f() * 43.0 } else { radius };
            a.spawn(x, y, radius, c, seed); b.spawn(x, y, radius, c, seed);
        }
        let sa = a.step(1.0 / 60.0);
        let sb = b.step(1.0 / 60.0);
        if check { for (x, y) in a.bytes.chunks_exact(4).zip(b.bytes.chunks_exact(4)) { total += 1; if x != y {
            // As seen: each channel times its alpha.
            let d = (0..3).map(|i| ((x[i] as i32 * x[3] as i32 - y[i] as i32 * y[3] as i32).abs() + 127) / 255).max().unwrap() as u8;
            if d > 0 { diff += 1; } if d > 2 { over2 += 1; } maxd = maxd.max(d); } } }
        if f >= warm {
            for i in 0..3 { ta[i] += [sa.0, sa.1, sa.2][i]; tb[i] += [sb.0, sb.1, sb.2][i]; }
            worst_a = worst_a.max(sa.0 + sa.1 + sa.2); worst_b = worst_b.max(sb.0 + sb.1 + sb.2);
        }
    }
    let ms = |t: f64| t / frames as f64 * 1e3;
    let (sa, sb) = (ms(ta.iter().sum()), ms(tb.iter().sum()));
    println!("n={n:4} r={radius:4}  ref {sa:7.3} ms (upd {:.3} paint {:.3} comp {:.3}, worst {:.2})  opt {sb:7.3} ms (upd {:.3} paint {:.3} comp {:.3}, worst {:.2})  x{:.1}  per blast {:.4} -> {:.4} ms  visible diff: {:.3}% of pixels, {:.4}% by more than 2 levels, max {maxd}",
        ms(ta[0]), ms(ta[1]), ms(ta[2]), worst_a * 1e3, ms(tb[0]), ms(tb[1]), ms(tb[2]), worst_b * 1e3, sa / sb, sa / a.live() as f64, sb / b.live() as f64, diff as f64 / total.max(1) as f64 * 100.0, over2 as f64 / total.max(1) as f64 * 100.0);
}

fn main() {
    for (n, r, f, wild) in [(1usize, 20.0, 600usize, false), (32, 7.5, 600, false), (32, 20.0, 600, false), (32, 30.0, 300, false), (64, 0.0, 600, true), (400, 20.0, 120, false), (1000, 20.0, 60, false)] {
        run(n, r, f, true, wild, 16);
    }
    run(400, 20.0, 120, true, false, 12);
    run(400, 20.0, 120, true, false, 8);
}
