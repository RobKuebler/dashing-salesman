//! PROTOTYPE, throwaway: which branching rule and extras make exact solve fast, and what does it prove? (tickets 08, 16)
//!
//!     cargo run --release -- selftest
//!     cargo run --release -- tiny [ROUNDS]            up to 11 cities, all endpoint modes: correct, and how long at worst?
//!     cargo run --release -- margin                  old and new rounding margin
//!     cargo run --release -- FILE.mat|FILE.tsp|euclid:N:SEED [--time S --start TOUR --rule 0..3 --path 1 --from A --to B ...]
mod search;
use search::*;
use std::{collections::HashMap, time::Instant};

/// Nearest city, after the cities in `first` and with `last` kept for the end.
fn nearest(s: &Instance, first: &[usize], last: Option<usize>) -> Vec<usize> {
    let mut tour = first.to_vec();
    let mut left: Vec<usize> = (0..s.n).filter(|x| !first.contains(x) && Some(*x) != last).collect();
    while !left.is_empty() {
        let x = *tour.last().unwrap();
        let i = (0..left.len()).min_by(|&a, &b| s.d(x, left[a]).total_cmp(&s.d(x, left[b]))).unwrap();
        tour.push(left.swap_remove(i));
    }
    tour.extend(last);
    tour
}

/// Endpoint modes as ticket 05 describes them: a locked edge from end to start, and a dummy city for a free end.
fn solve_mode(s: &Instance, path: bool, from: Option<usize>, to: Option<usize>, o: &Opts) -> (Vec<usize>, f64, Outcome) {
    let n = s.n;
    if !path || n == 1 { let r = solve(s, nearest(s, &[0], None), o, None); return (r.tour.clone(), r.cost, r); }
    let m = if to.is_some() { n } else { n + 1 };
    let mut c = vec![0.0; m * m];
    for a in 0..n { for b in 0..n { c[a * m + b] = s.d(a, b); } }
    let mut start = vec![];
    if let (Some(a), Some(b)) = (from, to) {
        if n == 2 { return (vec![a, b], s.d(a, b), solve(&Instance::new(1, vec![0.0]), vec![0], o, None)); }
        c[b * m + a] = 0.0; // the locked edge stays out of cost, bound and gap
        if s.symmetric { c[a * m + b] = 0.0; }
    }
    let mut w = Instance::new(m, c);
    w.locked = match (from, to) { (Some(a), Some(b)) => vec![(b, a)], (Some(a), None) => vec![(n, a)], _ => vec![] };
    if to.is_none() { w.hub = Some(n); start.push(n); }
    start.push(from.unwrap_or(0));
    let r = solve(&w, nearest(&w, &start, to), o, None);
    let mut t = r.tour.clone();
    // Cut the closed tour open: at the dummy city, or between end and start.
    let first = if to.is_none() { n } else { from.unwrap() };
    let i = t.iter().position(|&x| x == first).unwrap();
    t.rotate_left(i);
    let backwards = if let Some(b) = to { t[m - 1] != b } else { from.is_some_and(|a| t[1] != a) };
    if backwards { assert!(w.symmetric); t[1..].reverse(); }
    if to.is_none() { t.remove(0); }
    assert!(from.is_none_or(|a| t[0] == a) && to.is_none_or(|b| t[n - 1] == b), "wrong ends: {t:?}");
    let cost = t.windows(2).map(|e| s.d(e[0], e[1])).sum();
    (t, cost, r)
}

/// Test oracle: Held-Karp dynamic programming, no pruning to get wrong.
fn dynamic(s: &Instance) -> Vec<usize> {
    let n = s.n;
    if n == 1 { return vec![0]; }
    let m = n - 1; // paths from city 0 through a set of the cities 1.., ending at `e`
    let mut best = vec![(f64::INFINITY, 0usize); (1 << m) * m];
    for e in 0..m { best[(1 << e) * m + e] = (s.c[e + 1], 0); }
    for set in 1usize..1 << m {
        for e in (0..m).filter(|e| set >> e & 1 == 1) {
            let w = best[set * m + e].0;
            for x in (0..m).filter(|x| set >> x & 1 == 0) {
                let (to, v) = ((set | 1 << x) * m + x, w + s.c[(e + 1) * n + x + 1]);
                if v < best[to].0 { best[to] = (v, e); }
            }
        }
    }
    let mut set = (1 << m) - 1;
    let mut e = (0..m).min_by(|&a, &b| (best[set * m + a].0 + s.c[(a + 1) * n]).total_cmp(&(best[set * m + b].0 + s.c[(b + 1) * n]))).unwrap();
    let mut tour = vec![0];
    while set != 0 { tour.push(e + 1); let p = best[set * m + e].1; set ^= 1 << e; e = p; }
    tour[1..].reverse();
    tour
}

/// Test oracle for paths, on the original matrix: no dummy city, no locked edge.
fn dynamic_path(s: &Instance, from: Option<usize>, to: Option<usize>) -> f64 {
    let n = s.n;
    let mut best = vec![f64::INFINITY; (1 << n) * n];
    for a in 0..n { if from.is_none_or(|x| x == a) { best[(1 << a) * n + a] = 0.0; } }
    for set in 1usize..1 << n { for e in 0..n {
        let w = best[set * n + e];
        if w == f64::INFINITY { continue; }
        for x in (0..n).filter(|x| set >> x & 1 == 0) { let k = (set | 1 << x) * n + x; best[k] = best[k].min(w + s.d(e, x)); }
    } }
    (0..n).filter(|&e| to.is_none_or(|x| x == e)).map(|e| best[((1 << n) - 1) * n + e]).fold(f64::INFINITY, f64::min)
}

struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / 2f64.powi(53) }
    fn below(&mut self, n: usize) -> f64 { (self.unit() * n as f64).floor() }
}
fn planar(n: usize, side: usize, rounded: bool, r: &mut Rng) -> Instance {
    let p: Vec<(f64, f64)> = (0..n).map(|_| (r.below(side), r.below(side))).collect();
    Instance::new(n, (0..n * n).map(|k| { let (a, b) = (p[k / n], p[k % n]); let d = (a.0 - b.0).hypot(a.1 - b.1); if rounded { d.round() } else { d } }).collect())
}


const KINDS: [&str; 14] = ["rounded", "fractional", "many duplicate cities", "asymmetric", "asymmetric fractional", "asymmetric 0 to 3", "symmetric 0 to 3", "missing connections", "missing, fractional",
    "all costs equal", "symmetric matrix", "symmetric missing, fract.", "asymmetric 0 to 1", "clusters far apart"];
fn make(k: usize, n: usize, r: &mut Rng) -> Instance {
    let mut mirrored = |f: &mut dyn FnMut(&mut Rng) -> f64| { let m: Vec<f64> = (0..n * n).map(|_| f(r)).collect(); Instance::new(n, (0..n * n).map(|k| m[(k / n).min(k % n) * n + (k / n).max(k % n)]).collect()) };
    match k {
        6 => return mirrored(&mut |r| r.below(4)),
        10 => return mirrored(&mut |r| r.below(1000)),
        11 => return mirrored(&mut |r| if r.unit() < 0.5 { 1e9 } else { r.unit() }),
        _ => {}
    }
    match k {
        0 => planar(n, 1000, true, r),
        1 => planar(n, 1000, false, r),
        2 => planar(n, 3, false, r),
        3 => Instance::new(n, (0..n * n).map(|_| r.below(1000)).collect()),
        4 => Instance::new(n, (0..n * n).map(|_| r.unit()).collect()),
        5 => Instance::new(n, (0..n * n).map(|_| r.below(4)).collect()),
        7 => Instance::new(n, (0..n * n).map(|_| if r.unit() < 0.5 { 1e9 } else { r.below(1000) }).collect()),
        8 => Instance::new(n, (0..n * n).map(|_| if r.unit() < 0.5 { 1e9 } else { r.unit() }).collect()),
        9 => Instance::new(n, vec![7.0; n * n]),
        12 => Instance::new(n, (0..n * n).map(|_| r.below(2)).collect()),
        _ => { let p: Vec<(f64, f64)> = (0..n).map(|i| (r.unit() + (i % 3) as f64 * 1e4, r.unit())).collect(); Instance::new(n, (0..n * n).map(|k| (p[k / n].0 - p[k % n].0).hypot(p[k / n].1 - p[k % n].1)).collect()) }
    }
}
fn slack(s: &Instance, opt: f64) -> f64 { if s.whole { 0.0 } else { 2e-9 * opt } }

/// `only`: one kind, so that kinds can run as separate processes.
fn selftest(only: Option<usize>) {
    let base = Opts { root_iters: 100, ..Opts::default() };
    // Every rule, elimination and requiring on and off, prices that do not add up to 0, both margins.
    let setups = [base.clone(), Opts { rule: 0, ..base.clone() }, Opts { rule: 4, tilt: 0.05, ..base.clone() }, Opts { rule: 2, tilt: 0.1, ..base.clone() }, Opts { rule: 3, assignment: 0, ..base.clone() }, Opts { eliminate: false, require: false, rule: 2, ..base.clone() },
        Opts { root_iters: 3, iters: 4, near: 2, rounds: 1, tilt: 0.02, ..base.clone() }, Opts { root_iters: 1, iters: 2, near: 1, require: false, keep: true, old_margin: true, ..base.clone() }];
    std::thread::scope(|threads| for (k, kind) in KINDS.iter().enumerate().filter(|e| only.is_none_or(|x| x == e.0)) { let setups = &setups; threads.spawn(move || {
        let mut r = Rng(0x9E3779B97F4A7C15 + k as u64);
        let (mut count, mut nodes, mut most, mut paths) = (0, 0, 0, 0);
        let mut spent = vec![0.0; setups.len()];
        for n in (1..=11).chain([13, 14]) {
            if only.is_some() { println!("n={n} {nodes} nodes, most {most}, {spent:.2?}"); }
            // shortcut: far apart clusters need thousands of parts from 13 cities on (ticket 16), so they stop at 11.
            for _ in 0..if n <= 11 { 40 } else if k == 13 { 0 } else { 3 } {
                let s = make(k, n, &mut r);
                let best = dynamic(&s);
                let opt = s.cost(&best);
                let slack = slack(&s, opt);
                // The bad start matters: a start that is already optimal would hide a wrong bound.
                let mut bad: Vec<usize> = (0..n).collect();
                for _ in 0..20 { let mut t = bad.clone(); for i in 1..n { t.swap(i, r.below(i + 1) as usize); } if s.cost(&t) > s.cost(&bad) { bad = t; } }
                for start in [bad, nearest(&s, &[0], None)] {
                    for (j, o) in setups.iter().enumerate() {
                        let t0 = Instant::now();
                        let z = solve(&s, start.clone(), o, Some(&best));
                        spent[j] += t0.elapsed().as_secs_f64();
                        if t0.elapsed().as_secs_f64() > 1.0 { println!("{kind}: n={n} setup {j} took {:.1} s, {} nodes", t0.elapsed().as_secs_f64(), z.nodes); }
                        let mut seen = z.tour.clone();
                        seen.sort();
                        assert!(seen.iter().copied().eq(0..n), "{kind}: not a tour {z:?}");
                        assert!(z.proven && z.cost == s.cost(&z.tour) && (z.cost - opt).abs() <= slack, "{kind} n={n} rule {}: optimum {opt}, got {z:?}", o.rule);
                        assert!(z.bound <= opt + slack, "{kind}: final bound {} above {opt}", z.bound);
                        (count, nodes, most) = (count + 1, nodes + z.nodes, most.max(z.nodes));
                    }
                    for stop in [0, 1, 3] { // stopped early: an honest bound, and "proven" only if it is
                        let z = solve(&s, start.clone(), &Opts { max_nodes: stop, root_iters: 5, iters: 3, ..setups[0].clone() }, None);
                        assert!(z.bound <= opt + slack && z.cost >= opt - slack && (!z.proven || z.cost <= opt + slack), "{kind}: stopped, optimum {opt}, {z:?}");
                    }
                }
                if n > 11 { continue; }
                let (a, b) = (r.below(n) as usize, r.below(n) as usize);
                for (from, to) in [(None, None), (Some(a), None), (Some(a), Some(b))] {
                    if n > 1 && to == from && to.is_some() { continue; }
                    let opt = if n == 1 { 0.0 } else { dynamic_path(&s, from, to) };
                    for o in &setups[..6] {
                        let (t, cost, z) = solve_mode(&s, true, from, to, o);
                        let mut seen = t.clone();
                        seen.sort();
                        assert!(seen.iter().copied().eq(0..n) && z.proven && (cost - opt).abs() <= slack.max(2e-9 * opt * !s.whole as u8 as f64), "{kind} n={n} path {from:?} to {to:?}: optimum {opt}, got {cost} {t:?} {z:?}");
                        paths += 1;
                    }
                }
            }
        }
        println!("{kind:26} {count} tours and {paths} paths agree, {:.2} nodes on average, {most} at most; s per setup {spent:.1?}", nodes as f64 / count as f64);
    }); });
    println!("selftest ok");
}

/// What `solve` would run for up to 11 cities: nearest city, then the exact solve. Every result is checked by dynamic programming.
fn tiny(rounds: usize) {
    let mut r = Rng(12345);
    let o = Opts { root_iters: 100, ..Opts::default() };
    println!("mode                    kind                         solves   mean us    p99 us    max us  max nodes");
    for (mode, ends) in ["round trip", "both ends free", "fixed start, free end", "fixed start and end"].iter().zip(0..) {
        let (mut worst, mut total, mut oracle) = (0.0f64, 0, vec![]);
        for (k, kind) in KINDS.iter().enumerate() {
            let (mut times, mut most) = (vec![], 0);
            for i in 0..rounds {
                let n = if i % 2 == 0 { 11 } else { 1 + i / 2 % 11 };
                let s = make(k, n, &mut r);
                let a = r.below(n) as usize;
                let (from, to) = (if ends > 1 { Some(a) } else { None }, if ends > 2 { Some((a + 1 + r.below(n.max(2) - 1) as usize) % n) } else { None });
                let t0 = Instant::now();
                let (t, cost, z) = solve_mode(&s, ends > 0, from, to, &o);
                times.push(t0.elapsed().as_secs_f64() * 1e6);
                most = most.max(z.nodes);
                let t0 = Instant::now();
                let opt = if ends == 0 { s.cost(&dynamic(&s)) } else if n == 1 { 0.0 } else { dynamic_path(&s, from, to) };
                if n == 11 { oracle.push(t0.elapsed().as_secs_f64() * 1e6); }
                let mut seen = t.clone();
                seen.sort();
                assert!(seen.iter().copied().eq(0..n) && z.proven && (cost - opt).abs() <= slack(&s, opt), "{mode}, {kind}, n={n}: optimum {opt}, got {cost} {t:?}");
            }
            times.sort_by(f64::total_cmp);
            let max = times[times.len() - 1];
            println!("{mode:22}  {kind:26} {:8} {:9.1} {:9.1} {:9.1} {most:10}", times.len(), times.iter().sum::<f64>() / times.len() as f64, times[times.len() * 99 / 100], max);
            (worst, total) = (worst.max(max), total + times.len());
        }
        println!("{mode}: {total} solves correct, slowest {worst:.0} us; dynamic programming with 11 cities: mean {:.0} us, slowest {:.0} us", oracle.iter().sum::<f64>() / oracle.len() as f64, oracle.iter().cloned().fold(0.0, f64::max));
    }
}

/// Rounding margin scaled by the dearest edge of the matrix (ticket 08) against one scaled by the chosen edges.
fn margin() {
    for (k, sizes) in [(8, [11, 20, 30]), (11, [11, 20, 30]), (4, [11, 20, 30])] { for n in sizes {
        let (mut r, mut nodes, mut proven, mut time) = (Rng(99), [0, 0], [0, 0], [0.0, 0.0]);
        for _ in 0..40 {
            let s = make(k, n, &mut r);
            for old in [false, true] {
                let t0 = Instant::now();
                let z = solve(&s, nearest(&s, &[0], None), &Opts { max_nodes: 2000, seconds: 0.5, old_margin: old, ..Opts::default() }, None);
                nodes[old as usize] += z.nodes; proven[old as usize] += z.proven as u32; time[old as usize] += t0.elapsed().as_secs_f64();
            }
        }
        println!("{:26} n={n}: chosen edges {}/40 proven, {:.1} parts, {:.1} ms on average; dearest edge {}/40 proven, {:.1} parts, {:.1} ms", KINDS[k], proven[0], nodes[0] as f64 / 40.0, time[0] * 25.0, proven[1], nodes[1] as f64 / 40.0, time[1] * 25.0);
    } }
}

fn read(what: &str) -> Instance {
    if let Some(x) = what.strip_prefix("euclid:") {
        let (n, seed) = x.split_once(':').unwrap();
        return planar(n.parse().unwrap(), 1000, true, &mut Rng((seed.parse::<u64>().unwrap() + 1).wrapping_mul(0x9E3779B97F4A7C15)));
    }
    let text = std::fs::read_to_string(what).unwrap();
    if what.ends_with(".tsp") {
        let metric = if text.contains("CEIL_2D") { 2 } else { assert!(text.contains("EUC_2D")); 1 };
        let rows = text.lines().skip_while(|l| !l.starts_with("NODE_COORD")).skip(1);
        return Instance::plane(rows.map_while(|l| { let mut w = l.split_ascii_whitespace().skip(1); Some([w.next()?.parse().ok()?, w.next()?.parse().ok()?]) }).collect(), metric);
    }
    let mut w = text.split_ascii_whitespace(); // size, a letter, then the matrix
    let n: usize = w.next().unwrap().parse().unwrap();
    Instance::new(n, w.skip(1).take(n * n).map(|x| x.parse().unwrap()).collect())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let what = a.first().expect("selftest, tiny, FILE.mat, FILE.tsp or euclid:N:SEED");
    if what == "selftest" { return selftest(a.get(1).map(|x| x.parse().unwrap())); }
    if what == "margin" { return margin(); }
    if what == "tiny" { return tiny(a.get(1).map_or(200, |x| x.parse().unwrap())); }
    let m: HashMap<&str, &str> = a[1..].chunks(2).map(|e| (e[0].trim_start_matches("--"), e[1].as_str())).collect();
    let num = |k: &str, d: f64| m.get(k).map_or(d, |x| x.parse().unwrap());
    let d = Opts::default();
    let o = Opts { rule: num("rule", d.rule as f64) as u8, seconds: num("time", 10.0), max_nodes: num("nodes", 1e18) as u64, eliminate: num("eliminate", 1.0) > 0.0, require: num("require", 1.0) > 0.0, assignment: num("assignment", d.assignment as f64) as u8,
        root_iters: num("root", d.root_iters as f64) as usize, iters: num("iters", d.iters as f64) as usize, step: num("step", d.step), momentum: num("momentum", d.momentum), patience: num("patience", d.patience as f64) as usize,
        rounds: num("rounds", d.rounds as f64) as usize, near: num("near", d.near as f64) as usize, keep: num("keep", 0.0) > 0.0, max_links: num("links", d.max_links as f64) as usize, old_margin: num("oldmargin", 0.0) > 0.0, tilt: 0.0, root_patience: num("rootpat", d.root_patience as f64) as usize, cap: num("cap", d.cap), cands: num("cands", d.cands as f64) as usize, probe: num("probe", d.probe as f64) as usize };
    let s = read(what);
    let begin = Instant::now();
    let (first, cost, z);
    if num("path", 0.0) > 0.0 {
        let city = |k: &str| m.get(k).map(|x| x.parse().unwrap());
        let (_, c, r) = solve_mode(&s, true, city("from"), city("to"), &o);
        (first, cost, z) = (f64::NAN, c, r);
    } else {
        let start = match m.get("start") { Some(f) => std::fs::read_to_string(f).unwrap().split_ascii_whitespace().map(|x| x.parse().unwrap()).collect(), None => nearest(&s, &[0], None) };
        first = s.cost(&start);
        z = solve(&s, start, &o, None);
        cost = z.cost;
    }
    println!("{what} n={} symmetric={} start={first} cost={cost} bound={} gap={:.3} proven={} nodes={} trees={} root={:.2} links={} root_s={:.3} s={:.3}", s.n, s.symmetric, z.bound, 100.0 * (z.cost - z.bound) / z.bound, z.proven, z.nodes, z.trees, z.root, z.links, z.root_s, begin.elapsed().as_secs_f64());
}
