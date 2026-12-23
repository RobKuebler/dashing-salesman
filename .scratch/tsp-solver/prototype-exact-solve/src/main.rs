//! PROTOTYPE, throwaway: does branch and bound with 1-trees give correct proofs? (ticket 08)
//! Correct on very small instances is the goal; speed is not. No branching rules compared, no edge elimination.
//!
//!     cargo run --release -- selftest
//!     cargo run --release -- FILE.mat | euclid:N:SEED  [SECONDS]
use std::time::Instant;

const FREE: u8 = 0;
const REQUIRED: u8 = 1;
const EXCLUDED: u8 = 2;

struct Instance { n: usize, c: Vec<f64>, symmetric: bool, whole: bool }
impl Instance {
    fn new(n: usize, mut c: Vec<f64>) -> Self {
        assert!(n > 0 && c.len() == n * n);
        for i in 0..n { c[i * n + i] = 0.0; }
        assert!(c.iter().all(|x| x.is_finite() && *x >= 0.0));
        let symmetric = (0..n * n).all(|k| c[k] == c[k % n * n + k / n]);
        let top = c.iter().cloned().fold(0.0, f64::max);
        let whole = c.iter().all(|x| x.fract() == 0.0) && top * (n as f64) < 2f64.powi(53);
        Instance { n, c, symmetric, whole }
    }
    fn cost(&self, tour: &[usize]) -> f64 { (0..self.n).map(|i| self.c[tour[i] * self.n + tour[(i + 1) % self.n]]).sum() }
}

/// Marks and prices of a part of the search space. `bound`: no tour in it is cheaper (rounding included).
#[derive(Clone)]
struct Node { mark: Vec<u8>, out: Vec<f64>, into: Vec<f64>, bound: f64 }

impl Node {
    fn exclude(&mut self, s: &Instance, a: usize, b: usize) {
        self.mark[a * s.n + b] = EXCLUDED;
        if s.symmetric { self.mark[b * s.n + a] = EXCLUDED; }
    }
    /// Also excludes what a tour with this edge cannot contain. The edge must be free.
    fn require(&mut self, s: &Instance, a: usize, b: usize) {
        let n = s.n;
        if s.symmetric {
            self.mark[a * n + b] = REQUIRED;
            self.mark[b * n + a] = REQUIRED;
            for x in [a, b] {
                if (0..n).filter(|&y| self.mark[x * n + y] == REQUIRED).count() == 2 {
                    for y in 0..n { if y != x && self.mark[x * n + y] == FREE { self.exclude(s, x, y); } }
                }
            }
        } else {
            for y in 0..n { self.mark[a * n + y] = EXCLUDED; self.mark[y * n + b] = EXCLUDED; }
            self.mark[b * n + a] = EXCLUDED;
            self.mark[a * n + b] = REQUIRED;
        }
    }
    /// Do the required edges close a cycle that misses a city?
    fn short_cycle(&self, s: &Instance) -> bool {
        let n = s.n;
        let mut group: Vec<usize> = (0..n).collect();
        let (mut edges, mut cycles) = (0, 0);
        for a in 0..n {
            for b in 0..n {
                if self.mark[a * n + b] != REQUIRED || (s.symmetric && a > b) { continue; }
                edges += 1;
                let (x, y) = (group[a], group[b]);
                if x == y { cycles += 1; } else { for g in &mut group { if *g == x { *g = y; } } }
            }
        }
        cycles > 1 || (cycles == 1 && edges < n)
    }
    /// Cheaper allowed direction between two cities, required edges first: (not required, priced cost, from, to).
    fn link(&self, s: &Instance, a: usize, b: usize) -> Option<(bool, f64, usize, usize)> {
        [(a, b), (b, a)].into_iter().filter(|&(x, y)| self.mark[x * s.n + y] != EXCLUDED)
            .map(|(x, y)| (self.mark[x * s.n + y] != REQUIRED, s.c[x * s.n + y] + self.out[x] + self.into[y], x, y))
            .min_by(cheaper)
    }
    /// Cheapest 1-tree with the required edges: a spanning tree on cities 1.., plus two edges at city 0.
    /// Returns its value without the prices, already lowered by the rounding margin. None: no tour is possible.
    fn one_tree(&self, s: &Instance) -> Option<(f64, Vec<(usize, usize)>)> {
        let n = s.n;
        let (mut sum, mut edges) = (0.0, vec![]);
        let mut best: Vec<_> = (0..n).map(|x| if x > 1 { self.link(s, 1, x) } else { None }).collect();
        let mut inside = vec![false; n];
        inside[1] = true;
        for _ in 2..n {
            let x = (2..n).filter(|&x| !inside[x] && best[x].is_some()).min_by(|&x, &y| cheaper(&best[x].unwrap(), &best[y].unwrap()))?;
            let (_, w, a, b) = best[x].unwrap();
            sum += w;
            edges.push((a, b));
            inside[x] = true;
            for y in 2..n { if !inside[y] { best[y] = [best[y], self.link(s, x, y)].into_iter().flatten().min_by(cheaper); } }
        }
        let mut at0: Vec<_> = (1..n).filter_map(|x| self.link(s, 0, x)).collect();
        if at0.len() < 2 { return None; }
        at0.sort_by(cheaper);
        for &(_, w, a, b) in &at0[..2] { sum += w; edges.push((a, b)); }
        // Rounding: about 2n^2 additions-worth of relative error on terms no larger than `size`, with room to spare.
        let top = |v: &[f64]| v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let size = top(&s.c) + top(&self.out) + top(&self.into);
        let margin = 8.0 * (n * n) as f64 * f64::EPSILON * size;
        Some((sum - self.out.iter().sum::<f64>() - self.into.iter().sum::<f64>() - margin, edges))
    }
}
fn cheaper(a: &(bool, f64, usize, usize), b: &(bool, f64, usize, usize)) -> std::cmp::Ordering { a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)) }

/// Per city, how far the 1-tree is from a tour: (excess leaving, excess entering). Symmetric: degree - 2 in both.
fn excess(s: &Instance, edges: &[(usize, usize)]) -> (Vec<i32>, Vec<i32>) {
    let (mut out, mut into) = (vec![-1; s.n], vec![-1; s.n]);
    for &(a, b) in edges { out[a] += 1; into[b] += 1; }
    if s.symmetric { for x in 0..s.n { out[x] += into[x]; into[x] = out[x]; } }
    (out, into)
}
fn as_tour(s: &Instance, edges: &[(usize, usize)]) -> Vec<usize> {
    let (mut tour, mut left) = (vec![0], edges.to_vec());
    while tour.len() < s.n {
        let x = *tour.last().unwrap();
        let i = left.iter().position(|e| e.0 == x || (s.symmetric && e.1 == x)).unwrap();
        let (a, b) = left.swap_remove(i);
        tour.push(if a == x { b } else { a });
    }
    tour
}

#[derive(Debug)]
struct Outcome { tour: Vec<usize>, cost: f64, bound: f64, proven: bool, nodes: u64, root: f64 }

/// `known`: an optimal tour, for tests only. No node that contains it may be closed or bounded wrongly.
fn solve(s: &Instance, start: Vec<usize>, seconds: f64, max_nodes: u64, known: Option<&[usize]>) -> Outcome {
    let n = s.n;
    let begin = Instant::now();
    let (mut cost, mut tour) = (s.cost(&start), start);
    if n < 3 { return Outcome { tour, cost, bound: cost, proven: true, nodes: 0, root: cost }; }
    // Costs below this are worth looking for: 1 less for whole numbers, a billionth less otherwise.
    let reached = |bound: f64, cost: f64| if s.whole { bound.ceil() >= cost } else { bound >= cost - 1e-9 * cost };
    let mut open = vec![Node { mark: vec![FREE; n * n], out: vec![0.0; n], into: vec![0.0; n], bound: 0.0 }];
    for x in 0..n { open[0].mark[x * n + x] = EXCLUDED; }
    let (mut nodes, mut root) = (0, 0.0);
    while let Some(mut node) = open.pop() {
        if reached(node.bound, cost) { continue; }
        if nodes >= max_nodes || begin.elapsed().as_secs_f64() > seconds { open.push(node); break; }
        nodes += 1;
        let holds = known.filter(|t| (0..n * n).all(|k| {
            let (a, b) = (k / n, k % n);
            let has = (0..n).any(|i| { let (x, y) = (t[i], t[(i + 1) % n]); (x, y) == (a, b) || (s.symmetric && (y, x) == (a, b)) });
            match node.mark[k] { REQUIRED => has, EXCLUDED => !has, _ => true }
        }));
        if node.short_cycle(s) { assert!(holds.is_none(), "dropped the optimal tour"); continue; }
        // Subgradient ascent: raise the price where the tree has too many edges, lower it where too few.
        let (mut step, mut stale, mut prices) = (1.0, 0, node.clone());
        let mut tree = None;
        for _ in 0..if nodes == 1 { 1000 } else { 50 } {
            let Some((value, edges)) = prices.one_tree(s) else { break };
            if let Some(t) = holds { assert!(value <= s.cost(t), "bound {value} above optimum {}", s.cost(t)); }
            let (out, into) = excess(s, &edges);
            let off: i32 = out.iter().chain(&into).map(|x| x * x).sum::<i32>() / if s.symmetric { 2 } else { 1 };
            if off == 0 {
                let t = as_tour(s, &edges);
                let c = s.cost(&t);
                if c < cost { (cost, tour) = (c, t); }
            }
            if tree.is_none() || value > node.bound {
                (node.out, node.into) = (prices.out.clone(), prices.into.clone());
                tree = Some(edges);
            }
            if value > node.bound { node.bound = value; stale = 0; } else { stale += 1; }
            if off == 0 || reached(node.bound, cost) { break; }
            if stale == 10 { step /= 2.0; stale = 0; }
            let by = step * (cost - value).max(0.0) / off as f64;
            for x in 0..n { prices.out[x] += by * out[x] as f64; prices.into[x] += by * into[x] as f64; }
        }
        let Some(edges) = tree else { assert!(holds.is_none(), "dropped the optimal tour"); continue };
        if nodes == 1 { root = node.bound; }
        if reached(node.bound, cost) { continue; }
        // Branch on a free tree edge, at a city with too many edges if there is one. All required: a finished tour.
        let (out, into) = excess(s, &edges);
        let free = edges.iter().filter(|&&(a, b)| node.mark[a * n + b] == FREE);
        let Some(&(a, b)) = free.max_by_key(|&&(a, b)| out[a].max(into[b]).max(if s.symmetric { out[b] } else { 0 })) else { continue };
        let mut without = node.clone();
        without.exclude(s, a, b);
        node.require(s, a, b);
        open.push(without);
        open.push(node);
    }
    let proven = open.is_empty();
    let bound = open.iter().map(|o| if s.whole { o.bound.ceil() } else { o.bound }).fold(if s.whole { cost } else { cost - 1e-9 * cost }, f64::min);
    Outcome { tour, cost, bound, proven, nodes, root }
}

fn nearest_city(s: &Instance) -> Vec<usize> {
    let mut tour = vec![0];
    while tour.len() < s.n {
        let x = *tour.last().unwrap();
        tour.push((0..s.n).filter(|y| !tour.contains(y)).min_by(|&a, &b| s.c[x * s.n + a].total_cmp(&s.c[x * s.n + b])).unwrap());
    }
    tour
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

struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / 2f64.powi(53) }
    fn below(&mut self, n: usize) -> f64 { (self.unit() * n as f64).floor() }
}
fn planar(n: usize, side: usize, rounded: bool, r: &mut Rng) -> Instance {
    let p: Vec<(f64, f64)> = (0..n).map(|_| (r.below(side), r.below(side))).collect();
    Instance::new(n, (0..n * n).map(|k| { let (a, b) = (p[k / n], p[k % n]); let d = (a.0 - b.0).hypot(a.1 - b.1); if rounded { d.round() } else { d } }).collect())
}

fn selftest() {
    let kinds = ["rounded", "fractional", "many duplicate cities", "asymmetric", "asymmetric fractional", "asymmetric 0 to 3", "symmetric 0 to 3", "missing connections", "missing, fractional"];
    std::thread::scope(|threads| for (k, kind) in kinds.iter().enumerate() { threads.spawn(move || {
        let mut r = Rng(0x9E3779B97F4A7C15 + k as u64);
        let (mut count, mut nodes, mut most, mut root_exact) = (0, 0, 0, 0);
        for n in 1..=11 {
            for _ in 0..40 {
                let s = match k {
                    0 => planar(n, 1000, true, &mut r),
                    1 => planar(n, 1000, false, &mut r),
                    2 => planar(n, 3, false, &mut r),
                    3 => Instance::new(n, (0..n * n).map(|_| r.below(1000)).collect()),
                    4 => Instance::new(n, (0..n * n).map(|_| r.unit()).collect()),
                    5 => Instance::new(n, (0..n * n).map(|_| r.below(4)).collect()),
                    7 => Instance::new(n, (0..n * n).map(|_| if r.unit() < 0.5 { 1e9 } else { r.below(1000) }).collect()),
                    8 => Instance::new(n, (0..n * n).map(|_| if r.unit() < 0.5 { 1e9 } else { r.unit() }).collect()),
                    _ => { let m: Vec<f64> = (0..n * n).map(|_| r.below(4)).collect(); Instance::new(n, (0..n * n).map(|k| m[(k / n).min(k % n) * n + (k / n).max(k % n)]).collect()) }
                };
                let best = dynamic(&s);
                let opt = s.cost(&best);
                let slack = if s.whole { 0.0 } else { 2e-9 * opt };
                // The bad start matters: a start that is already optimal would hide a wrong bound.
                let mut bad: Vec<usize> = (0..n).collect();
                for _ in 0..20 { let mut t = bad.clone(); for i in 1..n { t.swap(i, r.below(i + 1) as usize); } if s.cost(&t) > s.cost(&bad) { bad = t; } }
                for start in [bad, nearest_city(&s)] {
                    for known in [None, Some(&best[..])] {
                        let o = solve(&s, start.clone(), f64::INFINITY, u64::MAX, known);
                        let mut seen = o.tour.clone();
                        seen.sort();
                        assert!(seen.iter().copied().eq(0..n), "{kind}: not a tour {o:?}");
                        assert!(o.proven && o.cost == s.cost(&o.tour) && (o.cost - opt).abs() <= slack, "{kind} n={n}: optimum {opt}, got {o:?}");
                        assert!(o.bound <= opt + slack, "{kind}: final bound {} above {opt}", o.bound);
                        (count, nodes, most) = (count + 1, nodes + o.nodes, most.max(o.nodes));
                        root_exact += (o.nodes <= 1) as u32;
                    }
                    for stop in [0, 1, 3] { // stopped early: an honest bound, and "proven" only if it is
                        let o = solve(&s, start.clone(), f64::INFINITY, stop, None);
                        assert!(o.bound <= opt + slack && o.cost >= opt - slack && (!o.proven || o.cost <= opt + slack), "{kind}: stopped, optimum {opt}, {o:?}");
                    }
                }
            }
        }
        println!("{kind:24} {count} solves agree, {root_exact} without branching, {:.1} nodes on average, {most} at most", nodes as f64 / count as f64);
    }); });
    println!("selftest ok");
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let what = a.first().expect("selftest, FILE.mat or euclid:N:SEED");
    if what == "selftest" { return selftest(); }
    let s = if let Some(x) = what.strip_prefix("euclid:") {
        let (n, seed) = x.split_once(':').unwrap();
        planar(n.parse().unwrap(), 1000, true, &mut Rng((seed.parse::<u64>().unwrap() + 1).wrapping_mul(0x9E3779B97F4A7C15)))
    } else {
        let text = std::fs::read_to_string(what).unwrap(); // size, a letter, then the matrix
        let mut w = text.split_ascii_whitespace();
        let n: usize = w.next().unwrap().parse().unwrap();
        Instance::new(n, w.skip(1).take(n * n).map(|x| x.parse().unwrap()).collect())
    };
    let begin = Instant::now();
    let start = nearest_city(&s);
    let first = s.cost(&start);
    let o = solve(&s, start, a.get(1).map_or(10.0, |x| x.parse().unwrap()), u64::MAX, None);
    println!("{what}: n={} symmetric={} start={first} cost={} bound={} gap={:.3}% proven={} nodes={} root={:.2} {:.2}s", s.n, s.symmetric, o.cost, o.bound, 100.0 * (o.cost - o.bound) / o.bound, o.proven, o.nodes, o.root, begin.elapsed().as_secs_f64());
    println!("tour: {:?}", o.tour);
    if s.n <= 20 { println!("dynamic programming: {}", s.cost(&dynamic(&s))); }
}
