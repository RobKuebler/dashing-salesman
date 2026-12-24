//! Ticket 20: a made-up street network, because no real road matrix may be downloaded. NOT real data.
//! rustc -O roadgen.rs; roadgen CITIES SEED ONEWAY% UNEVEN% > FILE.mat      travel times in tenths of a second
//! Streets on a shaken grid, four crossings per stop, 12% of the streets missing, every sixth one a fast main road that is always
//! two-way. ONEWAY% of the others go one way only. UNEVEN: how much slower each direction may be, at random.
use std::{cmp::Reverse, collections::BinaryHeap, io::Write};
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (n, oneway, uneven) = (a[0] as usize, a[2] as f64 / 100.0, a[3] as f64 / 100.0);
    let mut s = (a[1] + 1).wrapping_mul(0x9E3779B97F4A7C15);
    let mut r = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 11) as f64 / 2f64.powi(53) };
    let w = ((4 * n) as f64).sqrt().ceil() as usize + 1;
    let p: Vec<(f64, f64)> = (0..w * w).map(|i| ((i % w) as f64 + 0.6 * r(), (i / w) as f64 + 0.6 * r())).collect(); // in blocks of 100 m
    let mut g = [vec![vec![]; w * w], vec![vec![]; w * w]]; // out, in
    for i in 0..w * w { for (ok, j, main) in [(i % w + 1 < w, i + 1, i / w % 6 == 0), (i / w + 1 < w, i + w, i % w % 6 == 0)] {
        if !ok || (r() < 0.12 && !main) { continue; }
        let t = (p[i].0 - p[j].0).hypot(p[i].1 - p[j].1) * 1000.0 / if main { 16.0 } else { 7.0 + 5.0 * r() }; // metres per second
        let one = if !main && r() < oneway { 1 + (r() < 0.5) as u8 } else { 0 };
        for (x, y, skip) in [(i, j, 1), (j, i, 2)] { if one != skip { let c = (t * (1.0 + uneven * r())).round().max(1.0) as u32; g[0][x].push((y, c)); g[1][y].push((x, c)); } }
    } }
    let far = |g: &Vec<Vec<(usize, u32)>>, s: usize| { let mut d = vec![u32::MAX; w * w]; let mut h = BinaryHeap::from([Reverse((0, s))]); d[s] = 0;
        while let Some(Reverse((c, x))) = h.pop() { if c == d[x] { for &(y, l) in &g[x] { if c + l < d[y] { d[y] = c + l; h.push(Reverse((c + l, y))); } } } } d };
    let mid = (w / 12 * 6) * w + w / 12 * 6; // a crossing of two main roads
    let (o, i) = (far(&g[0], mid), far(&g[1], mid));
    let mut ok: Vec<usize> = (0..w * w).filter(|&x| o[x] < u32::MAX && i[x] < u32::MAX).collect(); // reachable both ways
    for x in 0..n { let y = x + (r() * (ok.len() - x) as f64) as usize; ok.swap(x, y); }
    let mut f = std::io::BufWriter::new(std::io::stdout().lock());
    writeln!(f, "{n} A").unwrap();
    for x in 0..n { let d = far(&g[0], ok[x]); for y in 0..n { assert!(d[ok[y]] < u32::MAX); write!(f, "{} ", d[ok[y]]).unwrap(); } writeln!(f).unwrap(); }
}
