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

use pixelfx::sheets::{self, Cache, Key};

fn main() {
    println!("-- one bake = ground + front + light for one seed, 30 fps, on one worker thread");
    for r in [8u16, 12, 20, 30, 45] {
        sheets::bake(Key { radius: r, color: COLORS[1], seed: 0 });
        let b: Vec<_> = (0..sheets::SEEDS).map(|seed| sheets::bake(Key { radius: r, color: COLORS[1], seed })).collect();
        let (ms, bytes) = (b.iter().map(|b| b.ms).sum::<f64>() / b.len() as f64, b.iter().map(|b| b.bytes).sum::<usize>());
        let mut cache = Cache::new();
        let t0 = std::time::Instant::now();
        for seed in 0..sheets::SEEDS { cache.get(Key { radius: r, color: COLORS[1], seed }); }
        while cache.len() < sheets::SEEDS as usize { std::thread::yield_now(); cache.poll(); }
        println!("radius {r:2}: {ms:6.2} ms per bake; all {} seeds ready {:5.2} ms after the first request; {:.2} MiB for the {} seeds",
            sheets::SEEDS, t0.elapsed().as_secs_f64() * 1e3, bytes as f64 / 1048576.0, sheets::SEEDS);
    }

    println!("-- a fight: 6 weapons, blasts kept alive at 60 Hz, a blast painted live only while its sheets bake");
    let weapons: [(u16, u32); 6] = [(20, COLORS[0]), (20, COLORS[1]), (30, COLORS[2]), (12, COLORS[3]), (8, COLORS[0]), (40, 0xff80c0ff)];
    for n in [400usize, 2000] {
        let (mut cache, mut scene, mut r) = (Cache::new(), pixelfx::Scene::new(W, H), Lcg(3));
        scene.threads = 16;
        // (x, y, sheets, age): three quads a frame each.
        let mut sprites: Vec<(f32, f32, std::sync::Arc<sheets::Baked>, f64)> = Vec::new();
        let (per_frame, mut acc, mut count) = (n as f64 / (1.6 * 60.0), 0.0, 0u32);
        let (mut live_painted, mut first_all_baked, mut quads, mut steady) = (0usize, None, 0usize, (0.0f64, 0usize, 0.0f64));
        for f in 0..360 {
            let t0 = std::time::Instant::now();
            cache.poll();
            acc += per_frame;
            while acc >= 1.0 {
                acc -= 1.0; count += 1;
                let (radius, color) = weapons[(r.f() * 6.0) as usize];
                let (x, y) = (140.0 + r.f() * 360.0, r.f() * 360.0);
                match cache.get(Key { radius, color, seed: (r.f() * sheets::SEEDS as f64) as u8 }) {
                    Some(b) => sprites.push((x as f32, y as f32, b, 0.0)),
                    None => { live_painted += 1; scene.spawn(x, y, radius as f64, color, count); }
                }
            }
            // The quads of this frame: where each sheet's current cel goes.
            let mut list: Vec<[f32; 4]> = Vec::with_capacity(sprites.len() * 3);
            for (x, y, b, age) in &mut sprites {
                let i = (*age * sheets::FPS) as usize;
                for sheet in [&b.ground, &b.front, &b.light] {
                    if let Some(Some(c)) = sheet.get(i) { list.push([*x + c.x as f32, *y + c.y as f32, c.w as f32, c.h as f32]); }
                }
                *age += 1.0 / 60.0;
            }
            sprites.retain(|s| ((s.3 * sheets::FPS) as usize) < s.2.front.len());
            let t1 = std::time::Instant::now();
            let s = scene.step(1.0 / 60.0);
            if scene.live() == 0 && cache.len() == 6 * sheets::SEEDS as usize && first_all_baked.is_none() { first_all_baked = Some(f); }
            quads = list.len();
            if f >= 240 { steady = (steady.0 + (t1 - t0).as_secs_f64(), steady.1 + 1, steady.2 + s.0 + s.1 + s.2); }
        }
        println!("{n:4} live: {live_painted} of {count} blasts painted live, none after frame {}; then per frame {:.3} ms to list {quads} quads, live painter {:.3} ms; cache {} sheets sets, {:.1} MiB",
            first_all_baked.map_or("?".into(), |f| f.to_string()), steady.0 / steady.1 as f64 * 1e3, steady.2 / steady.1 as f64 * 1e3, cache.len(), cache.bytes as f64 / 1048576.0);
    }
}
