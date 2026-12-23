//! Self-test: every bound against the optimum from dynamic programming, in all endpoint modes, and the check of all pairs
//! against a spanning tree built from the full matrix.
use super::*;

/// Optimal cost of a round trip, or of a path with the given ends.
fn optimum(s: &Inst, o: &Opts) -> f64 {
    let n = s.n;
    if n == 1 { return 0.0; }
    let mut f = vec![INF; n << n];
    for a in 0..n { if if o.path { o.start.is_none_or(|x| x == a) } else { a == 0 } { f[(1 << a) * n + a] = 0.0; } }
    for set in 1..1usize << n { for a in 0..n {
        let v = f[set * n + a];
        if v < INF { for b in 0..n { if set >> b & 1 == 0 { let at = (set | 1 << b) * n + b; f[at] = f[at].min(v + s.d(a, b)); } } }
    } }
    let full = ((1usize << n) - 1) * n;
    (0..n).filter(|&a| !o.path || o.end.is_none_or(|x| x == a)).map(|a| f[full + a] + if o.path { 0.0 } else { s.d(a, 0) }).fold(INF, f64::min)
}
fn points(n: usize, kind: usize, r: &mut Rng) -> Vec<[f64; 2]> {
    let hubs: Vec<[f64; 2]> = (0..3).map(|_| [r.unit() * 1e4, r.unit() * 1e4]).collect();
    (0..n).map(|_| match kind {
        0 => [r.unit() * 1000.0, r.unit() * 1000.0],
        1 => [r.below(3) as f64, r.below(3) as f64],                                               // many ties and duplicates
        2 => { let h = hubs[r.below(3)]; [h[0] + r.unit(), h[1] + r.unit()] }                      // clusters far apart
        3 => [7.0, 7.0],
        _ => [1e6 + r.unit(), 0.0],                                                                // a line, far from the origin
    }).collect()
}
/// Cheapest spanning tree of the complete graph (Prim), as the sum of its keys.
fn prim(s: &Inst, p: &[f64]) -> f64 {
    let (n, off) = (s.n, if s.sym { 0 } else { s.n });
    let key = |a: usize, b: usize| s.d(a, b) + (p[a] + p[off + b]);
    let (mut best, mut inside, mut u, mut sum) = (vec![INF; n], vec![false; n], 0, 0.0);
    for _ in 1..n {
        inside[u] = true;
        for v in 0..n { if !inside[v] { best[v] = best[v].min(key(u, v)).min(key(v, u)); } }
        u = (0..n).filter(|&v| !inside[v]).min_by(|&a, &b| best[a].total_cmp(&best[b])).unwrap();
        sum += best[u];
    }
    sum
}

pub fn run(part: usize) {
    if part == 0 || part == 1 { small(); }
    if part == 0 || part == 2 { pairs(); }
    if part == 0 || part == 3 { published(); }
    println!("selftest ok");
}
fn small() {
    let mut r = Rng(0x9E3779B97F4A7C15);
    let mut worst = f64::MIN;
    let (mut count, mut gap, mut wrong, mut tight) = ([0; 4], [0.0; 4], 0, [0; 4]);
    for turn in 0..24000 {
        let n = 1 + r.below(if turn % 8 == 0 { 10 } else { 8 });
        let kind = r.below(10);
        let mut s = if kind < 5 { Inst::plane(points(n, kind, &mut r), r.below(3) as u8) } else {
            let top = [5.0, 1000.0, 1e9][r.below(3)];
            let mut m: Vec<f64> = (0..n * n).map(|_| { let x = r.unit() * top; if kind == 6 { x.floor() } else if kind == 7 && r.below(3) == 0 { 1e9 } else { x } }).collect();
            if kind == 8 { m.fill(3.3); }
            if r.below(2) == 0 { for a in 0..n { for b in 0..a { m[a * n + b] = m[b * n + a]; } } }
            if kind == 9 { let u: Vec<f64> = (0..n).map(|_| r.unit() * 1e5).collect(); for a in 0..n { for b in 0..n { m[a * n + b] += u[b]; } } } // a share per city entered
            for a in 0..n { m[a * n + a] = 0.0; }
            Inst::matrix(n, m)
        };
        if kind < 5 && r.below(4) == 0 { s = Inst::matrix(n, (0..n * n).map(|k| s.d(k / n, k % n)).collect()); }
        let mode = r.below(4);
        let (a, b) = (r.below(n), r.below(n));
        let mut o = Opts { rounds: r.below(4) * 40, parts: 1 + r.below(3), near: 1 + r.below(4), quad: r.below(2), rows: r.below(3) == 0, local: r.below(2) == 0, assignment: r.below(3) > 0, filter: r.below(2) == 0, multi: [0.0, 1.0, 3.0][r.below(3)], skew: r.below(4) == 0, close: r.below(4) > 0, path: mode > 0, ..Opts::default() };
        if mode > 1 { o.start = Some(a); }
        if mode == 3 { if a == b { continue; } o.end = Some(b); }
        let opt = optimum(&s, &o);
        let low = lower_bound(&s, &Opts { audit: true, ..o.clone() });
        if n > 2 || o.path && n == 2 { let r = low.error / low.margin.max(1e-300); if low.error.abs() > 0.0 { worst = worst.max(r); } }
        assert!(low.bound <= opt, "bound {} above optimum {opt}: n={n} kind={kind} mode={mode} {o:?} {low:?}\n{:?}\n{:?}", low.bound, s.pts, s.m);
        assert!(low.margin <= 1e-9 * (opt + 1.0) || opt < 1e-3 * s.m.iter().cloned().fold(1.0, f64::max), "margin {} for {opt}", low.margin);
        if lower_bound(&s, &Opts { skip_check: true, ..o.clone() }).bound > opt { wrong += 1; }
        count[mode] += 1;
        if opt > 0.0 { gap[mode] += 100.0 * (1.0 - low.bound / opt); if low.bound >= opt * (1.0 - 1e-6) { tight[mode] += 1; } }
    }
    println!("bounds checked (round trip, free, start, start and end): {count:?}, mean % below the optimum {:?}, equal to it {tight:?}", [0, 1, 2, 3].map(|i| (gap[i] / count[i] as f64 * 100.0).round() / 100.0));
    println!("largest rounding error, as a share of the margin: {worst:.4}");
    assert!(wrong > 0 && worst < 1.0);
    println!("without the check of all pairs, {wrong} bounds would have been too high");

}
/// The check of all pairs at prices of any kind, against Prim on the full matrix.
fn pairs() {
    let mut r = Rng(0x2545F4914F6CDD1D);
    let mut found = 0;
    for turn in 0..1500 {
        let n = 3 + r.below(300);
        let mut s = Inst::plane(points(n, r.below(5), &mut r), r.below(3) as u8);
        let mut c: Vec<_> = s.pts.iter().cloned().zip(0..).collect();
        let mut kd = Kd::new(&mut c);
        s.pts = c.iter().map(|e| e.0).collect();
        let spread = [0.0, 1.0, 300.0, 1e5][r.below(4)];
        if turn % 3 == 2 { let mut m: Vec<f64> = (0..n * n).map(|k| s.d(k / n, k % n) + if turn % 2 == 0 { r.unit() * 10.0 } else { 0.0 }).collect(); for a in 0..n { m[a * n + a] = 0.0; } s = Inst::matrix(n, m); }
        let off = if s.sym { 0 } else { n };
        let p: Vec<f64> = (0..n + off).map(|_| (r.unit() - 0.5) * spread).collect();
        let mut es = edges(&s, off, (1..n as u32).map(|x| (x - 1, x)).collect());
        let mut w = Work::new(n, off);
        let sum = loop {
            w.tree(&es, &p, turn % 2 == 0);
            let t = order(n, off, &w.pick, INF);
            let more = if s.pts.is_empty() || turn % 5 == 0 { check_rows(&s, &p, &t) } else { check_kd(&s, &mut kd, &p, &t) };
            if more.is_empty() { break w.pick.iter().map(|e| e.k).sum::<f64>(); }
            found += more.len();
            es = edges(&s, off, es.iter().map(|e| (e.a, e.b - off as u32)).chain(more).collect());
        };
        let real = prim(&s, &p);
        assert!((sum - real).abs() <= 1e-9 * (1.0 + spread * n as f64 + real.abs()), "tree {sum}, but {real}: n={n}");
    }
    println!("check of all pairs: 1500 trees equal Prim's, {found} missing pairs found on the way");

}
fn published() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../bench/work/real/forftp/");
    for (name, opt) in [("br17", 39.0), ("ftv33", 1286.0), ("ftv35", 1473.0), ("ftv38", 1530.0), ("ry48p", 14422.0), ("ft53", 6905.0), ("ftv70", 1950.0), ("kro124p", 36230.0), ("rbg323", 1326.0), ("p43", 5620.0)] {
        let low = lower_bound(&load(&format!("{dir}{name}")), &Opts { rounds: 1000, parts: 4, ..Opts::default() });
        println!("{name}: bound {} of {opt}, assignment {:.0}", low.bound, low.assignment);
        assert!(low.bound <= opt);
    }
}
