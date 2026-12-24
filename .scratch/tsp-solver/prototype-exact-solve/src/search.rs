//! Branch and bound with 1-trees on a sparse list of edges (ticket 16).
//!
//! A link joins two cities and holds the cost of both directions; an infinite cost means that direction is excluded,
//! and a link with both excluded is dropped from the list. Costs are never changed otherwise.
use std::time::Instant;

pub const INF: f64 = f64::INFINITY;
const NONE: u32 = u32::MAX;

pub struct Instance { pub n: usize, pub c: Vec<f64>, pub pts: Vec<[f64; 2]>, pub metric: u8, pub symmetric: bool, pub whole: bool, pub locked: Vec<(usize, usize)>, pub hub: Option<usize> }
impl Instance {
    pub fn new(n: usize, mut c: Vec<f64>) -> Self {
        assert!(n > 0 && c.len() == n * n);
        for i in 0..n { c[i * n + i] = 0.0; }
        assert!(c.iter().all(|x| x.is_finite() && *x >= 0.0));
        let symmetric = (0..n * n).all(|k| c[k] == c[k % n * n + k / n]);
        let top = c.iter().cloned().fold(0.0, f64::max);
        let whole = c.iter().all(|x| x.fract() == 0.0) && top * (n as f64) < 2f64.powi(53);
        Instance { n, c, pts: vec![], metric: 0, symmetric, whole, locked: vec![], hub: None }
    }
    /// Coordinates: costs computed on demand, never a matrix. Metric 0 plain, 1 rounded, 2 rounded up.
    pub fn plane(pts: Vec<[f64; 2]>, metric: u8) -> Self {
        Instance { n: pts.len(), c: vec![], pts, metric, symmetric: true, whole: metric > 0, locked: vec![], hub: None }
    }
    #[inline(always)] pub fn d(&self, a: usize, b: usize) -> f64 {
        if self.pts.is_empty() { return self.c[a * self.n + b]; }
        let (x, y) = (self.pts[a][0] - self.pts[b][0], self.pts[a][1] - self.pts[b][1]);
        let d = (x * x + y * y).sqrt();
        match self.metric { 0 => d, 1 => (d + 0.5) as i64 as f64, _ => { let t = d as i64 as f64; if t < d { t + 1.0 } else { t } } }
    }
    pub fn cost(&self, tour: &[usize]) -> f64 { (0..self.n).map(|i| self.d(tour[i], tour[(i + 1) % self.n])).sum() }
    /// Can no tour contain this direction because of a locked edge?
    fn barred(&self, a: usize, b: usize) -> bool {
        self.locked.iter().any(|&(x, y)| if self.symmetric { false } else { (x == a) != (y == b) || (x == b && y == a) })
    }
}

#[derive(Clone)]
pub struct Opts {
    pub rule: u8, pub seconds: f64, pub max_nodes: u64, pub eliminate: bool, pub require: bool, pub assignment: u8,
    pub root_iters: usize, pub iters: usize, pub step: f64, pub momentum: f64, pub patience: usize, pub rounds: usize, pub near: usize, pub keep: bool, pub max_links: usize, pub old_margin: bool, pub tilt: f64, pub root_patience: usize, pub cap: f64, pub cands: usize, pub probe: usize,
}
impl Default for Opts {
    fn default() -> Self { Opts { rule: 4, seconds: INF, max_nodes: u64::MAX, eliminate: true, require: true, assignment: 1, root_iters: 10000, iters: 30, step: 0.5, momentum: 0.3, patience: 5, rounds: 2, near: 12, keep: false, max_links: 20_000_000, old_margin: false, tilt: 0.0, root_patience: 100, cap: 2.0, cands: 5, probe: 10 } }
}
#[derive(Debug, Clone)]
pub struct Outcome { pub tour: Vec<usize>, pub cost: f64, pub bound: f64, pub proven: bool, pub nodes: u64, pub trees: u64, pub root: f64, pub links: usize, pub root_s: f64 }

/// `req`: 0 free, 1 a to b required (symmetric: the edge), 2 b to a required.
#[derive(Clone, Copy)]
struct Link { a: u32, b: u32, ab: f64, ba: f64, rc: f64, seen: u32, req: u8 }

struct Node { links: Vec<Link>, p: Vec<f64>, bound: f64 }

/// Working memory for one 1-tree, reused. Prices `p`: symmetric one per city, asymmetric n for leaving, then n for entering.
struct Work<const SYM: bool> {
    n: usize, first: Vec<u32>, adj: Vec<(u32, u32)>, ab: Vec<f64>, ba: Vec<f64>, key: Vec<f64>,
    best: Vec<f64>, via: Vec<u32>, parent: Vec<u32>, inside: Vec<bool>, fringe: Vec<u32>, order: Vec<u32>, depth: Vec<u32>,
    out: Vec<i32>, into: Vec<i32>, special: usize, leaf: u32, pair: [(u32, bool); 2], pair_key: f64, margin: f64, trees: u64, top_cost: f64,
}
type Two = [(f64, u32, u32); 2]; // cheapest two: key, other city, link
fn put(t: &mut Two, e: (f64, u32, u32)) { if e.0 < t[0].0 { t[1] = t[0]; t[0] = e; } else if e.0 < t[1].0 { t[1] = e; } }
const EMPTY: Two = [(INF, NONE, NONE); 2];
/// Cheapest way to leave to one city and arrive from another.
fn pair(o: &Two, i: &Two) -> (f64, u32, u32) {
    let mut r = (INF, NONE, NONE);
    for x in o { for y in i { if x.1 != y.1 && x.0 + y.0 < r.0 { r = (x.0 + y.0, x.2, y.2); } } }
    r
}

impl<const SYM: bool> Work<SYM> {
    fn new(n: usize, top_cost: f64) -> Self {
        Work { n, first: vec![], adj: vec![], ab: vec![], ba: vec![], key: vec![], best: vec![0.0; n], via: vec![0; n], parent: vec![0; n], inside: vec![false; n], fringe: vec![], order: vec![], depth: vec![0; n],
            out: vec![0; n], into: vec![0; n], special: 0, leaf: 0, pair: [(0, false); 2], pair_key: 0.0, margin: 0.0, trees: 0, top_cost }
    }
    fn load(&mut self, links: &[Link]) {
        let n = self.n;
        self.first.clear();
        self.first.resize(n + 2, 0);
        for l in links { self.first[l.a as usize + 2] += 1; self.first[l.b as usize + 2] += 1; }
        for i in 2..n + 2 { self.first[i] += self.first[i - 1]; }
        self.adj.resize(2 * links.len(), (0, 0));
        for (i, l) in links.iter().enumerate() {
            for (x, y) in [(l.a, l.b), (l.b, l.a)] { let f = &mut self.first[x as usize + 1]; self.adj[*f as usize] = (y, i as u32); *f += 1; }
        }
        for v in [&mut self.ab, &mut self.ba, &mut self.key] { v.resize(links.len(), 0.0); }
    }
    fn row(&self, x: usize) -> std::ops::Range<usize> { self.first[x] as usize..self.first[x + 1] as usize }
    /// Cheapest two ways out of and into city `x`, leaving out one link in one direction.
    fn ways(&self, links: &[Link], x: usize, without: (u32, bool)) -> (Two, Two) {
        let (mut o, mut i) = (EMPTY, EMPTY);
        for &(y, l) in &self.adj[self.row(x)] {
            let leaves = links[l as usize].a as usize == x; // a to b leaves x
            let (ka, kb) = (self.ab[l as usize], self.ba[l as usize]);
            if (l, false) != without { put(if leaves { &mut o } else { &mut i }, (ka, y, l)); }
            if (l, true) != without { put(if leaves { &mut i } else { &mut o }, (kb, y, l)); }
        }
        (o, i)
    }
    /// Cheapest 1-tree containing the required links: a spanning tree, plus the second edge of the leaf where that is dearest.
    /// Returns its value without the prices, lowered by the rounding margin. None: no tour is possible.
    fn tree(&mut self, links: &[Link], p: &[f64]) -> Option<f64> {
        let n = self.n;
        self.trees += 1;
        for (i, l) in links.iter().enumerate() {
            let (a, b) = (l.a as usize, l.b as usize);
            // The two prices are added first, so that a link has the same key whichever end it is seen from.
            self.ab[i] = l.ab + (p[a] + p[if SYM { b } else { n + b }]);
            if !SYM { self.ba[i] = l.ba + (p[b] + p[n + a]); }
            self.key[i] = if l.req > 0 { -INF } else if SYM { self.ab[i] } else { self.ab[i].min(self.ba[i]) };
        }
        self.inside.fill(false);
        self.via.fill(NONE);
        self.order.clear();
        self.fringe.clear();
        self.parent[0] = NONE;
        let mut heap = std::collections::BinaryHeap::new();
        let mut u = 0usize;
        loop {
            self.inside[u] = true;
            self.order.push(u as u32);
            if self.order.len() == n { break; }
            for i in self.row(u) {
                let (v, l) = self.adj[i];
                let (vi, k) = (v as usize, self.key[l as usize]);
                if self.inside[vi] { continue; }
                if self.via[vi] == NONE { if n <= 1000 { self.fringe.push(v); } } else if k >= self.best[vi] { continue; }
                self.best[vi] = k; self.via[vi] = l; self.parent[vi] = u as u32;
                if n > 1000 { heap.push((std::cmp::Reverse(Total(k)), v)); }
            }
            if n > 1000 {
                u = loop { let (_, v) = heap.pop()?; if !self.inside[v as usize] { break v as usize } };
            } else {
                let (mut at, mut low) = (usize::MAX, INF);
                for (i, &v) in self.fringe.iter().enumerate() { if self.best[v as usize] < low { low = self.best[v as usize]; at = i; } }
                if at == usize::MAX { return None; }
                u = self.fringe.swap_remove(at) as usize;
            }
        }
        self.out.fill(0);
        self.into.fill(0);
        for i in 1..n { let l = self.via[self.order[i] as usize]; self.degree(links, l, self.flipped(links, l), 1); }
        // Any leaf can be the city left out of the spanning tree; the bound is valid for each, so take the best.
        let mut top = (-INF, 0, 0u32, [(0u32, false); 2]);
        for x in 0..n {
            if self.out[x] + self.into[x] != if SYM { 2 } else { 1 } { continue; }
            let l = if x == 0 { self.via[self.order[1] as usize] } else { self.via[x] };
            let e = if SYM {
                let mut two = EMPTY;
                for &(y, m) in &self.adj[self.row(x)] { if m != l { put(&mut two, (self.ab[m as usize], y, m)); } }
                (two[0].0, x, l, [(l, false), (two[0].2, false)])
            } else {
                let (o, i) = self.ways(links, x, (NONE, false));
                let q = pair(&o, &i);
                if q.0 == INF { return None; }
                (q.0 - self.real(l), x, l, [(q.1, links[q.1 as usize].a as usize != x), (q.2, links[q.2 as usize].b as usize != x)])
            };
            if e.0 == INF { return None; }
            if e.0 > top.0 { top = e; }
        }
        (self.special, self.leaf, self.pair) = (top.1, top.2, top.3);
        self.degree(links, self.leaf, self.flipped(links, self.leaf), -1);
        for (l, f) in self.pair { self.degree(links, l, f, 1); }
        self.pair_key = self.pair.iter().map(|&(l, f)| if f { self.ba[l as usize] } else { self.ab[l as usize] }).sum();
        // Value = chosen costs + prices * (degree - wanted). See `margin` in the ticket for why the chosen edges suffice.
        let (mut sum, mut size) = (0.0, 0.0);
        self.chosen(links, |w, l, f| { let c = if f { links[l].ba } else { links[l].ab }; let _ = w; sum += c; size += c; });
        for x in 0..n {
            if SYM { let g = (self.out[x] - 2) as f64; sum += p[x] * g; size += p[x].abs() * (g + 4.0); }
            else { let (g, h) = ((self.out[x] - 1) as f64, (self.into[x] - 1) as f64); sum += p[x] * g + p[n + x] * h; size += p[x].abs() * (g + 3.0) + p[n + x].abs() * (h + 3.0); }
        }
        self.margin = if self.top_cost > 0.0 { 8.0 * (n * n) as f64 * f64::EPSILON * (self.top_cost + 2.0 * p.iter().fold(0.0f64, |m, x| m.max(x.abs()))) } else { 16.0 * (n + 1) as f64 * f64::EPSILON * size };
        Some(sum - self.margin)
    }
    fn chosen(&self, links: &[Link], mut f: impl FnMut(&Self, usize, bool)) {
        for i in 1..self.n { let l = self.via[self.order[i] as usize]; if l != self.leaf { f(self, l as usize, self.flipped(links, l)); } }
        for (l, d) in self.pair { f(self, l as usize, d); }
    }
    /// Key of the direction a tree uses, also for required links.
    fn real(&self, l: u32) -> f64 { if SYM { self.ab[l as usize] } else { self.ab[l as usize].min(self.ba[l as usize]) } }
    /// Does the tree use this link from b to a?
    fn flipped(&self, links: &[Link], l: u32) -> bool { !SYM && if links[l as usize].req > 0 { links[l as usize].req == 2 } else { self.ba[l as usize] < self.ab[l as usize] } }
    /// Symmetric: `out` and `into` both hold the full degree.
    fn degree(&mut self, links: &[Link], l: u32, flip: bool, by: i32) {
        let (a, b) = (links[l as usize].a as usize, links[l as usize].b as usize);
        let (a, b) = if flip { (b, a) } else { (a, b) };
        self.out[a] += by; self.into[b] += by;
        if SYM { self.out[b] += by; self.into[a] += by; }
    }
    /// Squared distance from a tour. Zero: the 1-tree is one.
    fn off(&self) -> i64 { if SYM { self.out.iter().map(|&x| ((x - 2) * (x - 2)) as i64).sum() } else { self.out.iter().chain(&self.into).map(|&x| ((x - 1) * (x - 1)) as i64).sum() } }
    fn as_tour(&self, links: &[Link]) -> Vec<usize> {
        let mut next = vec![vec![]; self.n];
        self.chosen(links, |_, l, f| { let (a, b) = (links[l].a as usize, links[l].b as usize); if f { next[b].push(a) } else { next[a].push(b); if SYM { next[b].push(a); } } });
        let (mut tour, mut last) = (vec![0], usize::MAX);
        while tour.len() < self.n { let x = *tour.last().unwrap(); let y = *next[x].iter().find(|&&y| y != last).unwrap(); tour.push(y); last = if SYM { x } else { usize::MAX }; }
        tour
    }
}
#[derive(PartialEq, PartialOrd, Clone, Copy)]
struct Total(f64);
impl Eq for Total {}
impl Ord for Total { fn cmp(&self, o: &Self) -> std::cmp::Ordering { self.0.total_cmp(&o.0) } }

struct Search<'a, const SYM: bool> { s: &'a Instance, o: &'a Opts, w: Work<SYM>, tour: Vec<usize>, cost: f64, begin: Instant, known: Option<(Vec<(usize, usize)>, f64)>, pair: Option<(Node, Node)>, again: Option<(Vec<f64>, f64)> }

/// Would a bound this high rule out every tour worth looking for: 1 cheaper for whole numbers, a billionth otherwise?
fn reached(s: &Instance, cost: f64, bound: f64) -> bool { if s.whole { bound.ceil() >= cost } else { bound >= cost - 1e-9 * cost } }

impl<'a, const SYM: bool> Search<'a, SYM> {
    fn reached(&self, bound: f64) -> bool { reached(self.s, self.cost, bound) }
    fn late(&self) -> bool { self.begin.elapsed().as_secs_f64() > self.o.seconds }
    /// Tests only: do the links still allow the known optimal tour, although nothing as good was found yet?
    fn holds(&self, links: &[Link]) -> bool {
        let Some((t, opt)) = &self.known else { return false };
        if self.cost <= opt + 2e-9 * opt { return false; }
        let has = |a: usize, b: usize, need: bool| links.iter().any(|l| { let (x, y) = (l.a as usize, l.b as usize); (x, y) == (a, b) && l.ab < INF && (!need || l.req == 1) || (x, y) == (b, a) && if SYM { !need || l.req == 1 } else { l.ba < INF && (!need || l.req == 2) } });
        t.iter().all(|&(a, b)| has(a, b, false)) && links.iter().filter(|l| l.req > 0).all(|l| { let (x, y) = if l.req == 1 { (l.a, l.b) } else { (l.b, l.a) }; let e = (x as usize, y as usize); t.contains(&e) || SYM && t.contains(&(e.1, e.0)) })
    }
    /// Raise prices where the 1-tree has too many edges, lower them where it has too few. Leaves the best prices in `p`.
    fn ascend(&mut self, links: &mut [Link], p: &mut Vec<f64>, iters: usize, mut step: f64, patience: usize, floor: f64) -> Option<f64> {
        let last = step / 1000.0;
        self.w.load(links);
        let (n, holds) = (self.s.n, self.holds(links));
        let (mut top, mut good, mut stale, mut before) = (-INF, p.clone(), 0, vec![0.0; p.len()]);
        if self.o.rule >= 3 { for l in links.iter_mut() { l.seen = 0; } }
        for it in 0..iters {
            let v = self.w.tree(links, p)?.max(0.0);
            if holds { let opt = self.known.as_ref().unwrap().1; assert!(v <= opt, "bound {v} above optimum {opt}"); }
            if self.o.rule >= 3 && it >= iters / 2 { let mut l2 = vec![]; self.w.chosen(links, |_, l, _| l2.push(l)); for l in l2 { links[l].seen += 1; } }
            let off = self.w.off();
            if off == 0 {
                let t = self.w.as_tour(links);
                let c = self.s.cost(&t);
                if c < self.cost { (self.cost, self.tour) = (c, t); }
            }
            if v > top { top = v; good.copy_from_slice(p); stale = 0; } else { stale += 1; }
            if off == 0 || self.reached(top.max(floor)) || it % 16 == 15 && self.late() { break; }
            if stale >= patience { step /= 2.0; stale = 0; if step < last { break; } }
            // A bad incumbent (say, with a missing connection) must not make the prices huge.
            let mut size = 0.0;
            self.w.chosen(links, |_, l, f| size += if f { links[l].ba } else { links[l].ab });
            let room = if size > 0.0 { (self.cost - v).min(self.o.cap * size) } else { self.cost - v };
            let by = step * room.max(0.0) / off as f64;
            let m = self.o.momentum;
            for x in 0..p.len() {
                let g = if SYM { self.w.out[x] - 2 } else if x < n { self.w.out[x] - 1 } else { self.w.into[x - n] - 1 } as f64;
                p[x] += by * ((1.0 - m) * g + m * before[x]);
                before[x] = g;
            }
        }
        p.copy_from_slice(&good);
        Some(top.max(floor))
    }
    /// Drops links that no better tour can contain, requires those that every better tour contains, and rates the tree's links by `rc`,
    /// how much the bound rises without them. `bound` in here is the value of this very tree: other prices would not fit.
    fn filter(&mut self, links: &mut [Link], p: &[f64]) -> Option<usize> {
        let bound = self.w.tree(links, p)? - self.w.margin;
        let (n, w, mut changed) = (self.s.n, &mut self.w, 0);
        for l in links.iter_mut() { l.rc = -1.0; }
        w.depth[0] = 0;
        for i in 1..n { let v = w.order[i] as usize; w.depth[v] = w.depth[w.parent[v] as usize] + 1; }
        let mut in_tree = vec![false; links.len()];
        for i in 1..n { in_tree[w.via[w.order[i] as usize] as usize] = true; }
        in_tree[w.leaf as usize] = false;
        let mut other = vec![INF; n]; // cheapest replacement for the tree link above each city
        let x = w.special as u32;
        let (cost, s, eliminate) = (self.cost, self.s, self.o.eliminate);
        // Would the bound with a link of key `k` instead of one of key `m` be too high?
        let fails = |k: f64, m: f64| eliminate && reached(s, cost, bound + (k - m) - 8.0 * f64::EPSILON * (k.abs() + if m.is_finite() { m.abs() } else { 0.0 }));
        let mut path = vec![];
        for i in 0..links.len() {
            let l = &mut links[i];
            if l.req > 0 || l.a == x || l.b == x { continue; }
            if in_tree[i] {
                if SYM { continue; }
                let v = if w.parent[l.a as usize] == l.b { l.a } else { l.b } as usize;
                let flip = w.ba[i] < w.ab[i];
                let (k, m) = if flip { (w.ab[i], w.ba[i]) } else { (w.ba[i], w.ab[i]) };
                if k == INF { continue; }
                if fails(k, m) { if flip { l.ab = INF } else { l.ba = INF } changed += 1; } else { other[v] = other[v].min(k); }
                continue;
            }
            let (mut a, mut b, mut m) = (l.a as usize, l.b as usize, -INF);
            path.clear();
            while a != b {
                if w.depth[a] < w.depth[b] { std::mem::swap(&mut a, &mut b); }
                path.push(a);
                m = m.max(w.key[w.via[a] as usize]);
                a = w.parent[a] as usize;
            }
            // Every link on the path required: this one would close a cycle that misses city `x`.
            let mut low = INF;
            if l.ab < INF { if m == -INF || fails(w.ab[i], m) { l.ab = INF; changed += 1; } else { low = w.ab[i]; } }
            if !SYM && l.ba < INF { if m == -INF || fails(w.ba[i], m) { l.ba = INF; changed += 1; } else { low = low.min(w.ba[i]); } }
            for &v in &path { other[v] = other[v].min(low); }
        }
        // The city left out: its two edges trade places only among themselves.
        let xi = x as usize;
        if SYM {
            let (e, f) = (w.pair[0].0 as usize, w.pair[1].0 as usize);
            let m = if links[e].req > 0 { w.ab[f] } else if links[f].req > 0 { w.ab[e] } else { w.ab[e].max(w.ab[f]) };
            let both = links[e].req > 0 && links[f].req > 0;
            let mut third = INF;
            for &(_, l) in &w.adj[w.row(xi)] {
                let l = l as usize;
                if l == e || l == f { continue; }
                if both || fails(w.ab[l], m) { links[l].ab = INF; changed += 1; } else { third = third.min(w.ab[l]); }
            }
            for l in [e, f] { links[l].rc = third - w.ab[l]; }
        } else {
            let (o, i) = w.ways(links, xi, (NONE, false));
            let q = w.pair_key;
            for j in w.row(xi) {
                let (_, l) = w.adj[j];
                let l = l as usize;
                let y = w.adj[j].0;
                let only = |k: f64| [(k, y, l as u32), (INF, NONE, NONE)];
                let leaves = links[l].a == x;
                for flip in [false, true] {
                    let k = if flip { w.ba[l] } else { w.ab[l] };
                    if k == INF || links[l].req > 0 || w.pair.contains(&(l as u32, flip)) { continue; }
                    let v = if leaves != flip { pair(&only(k), &i).0 } else { pair(&o, &only(k)).0 };
                    if fails(v, q) { if flip { links[l].ba = INF } else { links[l].ab = INF } changed += 1; }
                }
            }
            for (l, flip) in w.pair {
                let (o, i) = w.ways(links, xi, (l, flip));
                links[l as usize].rc = pair(&o, &i).0 - q;
            }
        }
        for i in 1..n { let v = w.order[i] as usize; let l = w.via[v]; if l != w.leaf { links[l as usize].rc = other[v] - w.real(l); } }
        if self.o.require {
            let mut must = vec![];
            w.chosen(links, |w, l, f| if links[l].req == 0 && reached(s, cost, bound + links[l].rc - 8.0 * f64::EPSILON * (links[l].rc.abs() + 2.0 * w.real(l as u32).abs())) { must.push((l, f)); });
            for (l, f) in must { links[l].req = 1 + f as u8; if !SYM { if f { links[l].ab = INF } else { links[l].ba = INF } } changed += 1; }
        }
        Some(changed)
    }
    /// Draws the obvious conclusions until nothing changes. Only valid once every edge missing from the list is excluded.
    fn propagate(&self, links: &mut Vec<Link>) -> Option<usize> {
        let n = self.s.n;
        let mut total = 0;
        let (mut live, mut req, mut group) = (vec![0u32; 2 * n], vec![0u32; 2 * n], vec![0u32; n]);
        fn find(g: &mut [u32], mut x: u32) -> u32 { while g[x as usize] != x { g[x as usize] = g[g[x as usize] as usize]; x = g[x as usize]; } x }
        loop {
            links.retain(|l| l.ab < INF || !SYM && l.ba < INF);
            live.fill(0); req.fill(0);
            let mut size = vec![1u32; n];
            for (i, g) in group.iter_mut().enumerate() { *g = i as u32; }
            let (mut count, mut closed, mut changed) = (0, 0, 0);
            for l in links.iter() {
                let (a, b) = (l.a as usize, l.b as usize);
                if SYM { live[a] += 1; live[b] += 1; if l.req > 0 { req[a] += 1; req[b] += 1; } }
                else {
                    if l.ab < INF { live[a] += 1; live[n + b] += 1; if l.req == 1 { req[a] += 1; req[n + b] += 1; } }
                    if l.ba < INF { live[b] += 1; live[n + a] += 1; if l.req == 2 { req[b] += 1; req[n + a] += 1; } }
                }
                if l.req > 0 {
                    count += 1;
                    let (x, y) = (find(&mut group, l.a), find(&mut group, l.b));
                    if x == y { closed += 1; } else { group[x as usize] = y; size[y as usize] += size[x as usize]; }
                }
            }
            let want = if SYM { 2 } else { 1 };
            if closed > 1 || closed == 1 && count < n || (0..if SYM { n } else { 2 * n }).any(|x| live[x] < want || req[x] > want) { return None; }
            for l in links.iter_mut().filter(|l| l.req == 0) {
                let (a, b) = (l.a as usize, l.b as usize);
                let g = find(&mut group, l.a);
                let cycle = g == find(&mut group, l.b) && (size[g as usize] as usize) < n;
                if SYM {
                    if cycle || req[a] == 2 || req[b] == 2 { l.ab = INF; changed += 1; } else if live[a] == 2 || live[b] == 2 { l.req = 1; changed += 1; }
                } else {
                    if l.ab < INF && (cycle || req[a] > 0 || req[n + b] > 0) { l.ab = INF; changed += 1; }
                    if l.ba < INF && (cycle || req[b] > 0 || req[n + a] > 0) { l.ba = INF; changed += 1; }
                    if l.ab < INF && (live[a] == 1 || live[n + b] == 1) { l.req = 1; l.ba = INF; changed += 1; }
                    else if l.ba < INF && (live[b] == 1 || live[n + a] == 1) { l.req = 2; l.ab = INF; changed += 1; }
                }
            }
            if changed == 0 { return Some(total); }
            total += changed;
        }
    }
    /// Prices on a few cheap links per city, then every pair of cities checked against the tree: first until no missing link would
    /// make it cheaper, so that the bound holds for all edges, then to keep only links a better tour may use. Needs no matrix.
    fn root(&mut self) -> (Vec<Link>, Vec<f64>, f64, bool) {
        let (s, n) = (self.s, self.s.n);
        let mut pairs: Vec<(u32, u32)> = vec![];
        let mut add = |a: usize, b: usize| pairs.push((a.min(b) as u32, a.max(b) as u32));
        let mut row: Vec<(f64, usize)> = vec![];
        for a in 0..n {
            for into in [false, true] {
                if SYM && into { continue; }
                row.clear();
                row.extend((0..n).filter(|&b| b != a).map(|b| (if into { s.d(b, a) } else { s.d(a, b) }, b)));
                let k = self.o.near.min(row.len());
                if k < row.len() { row.select_nth_unstable_by(k - 1, |x, y| x.0.total_cmp(&y.0)); }
                for e in &row[..k] { add(a, e.1); }
            }
            add(self.tour[a], self.tour[(a + 1) % n]);
            if let Some(h) = s.hub && h != a { add(a, h); }
        }
        for &(a, b) in &s.locked { add(a, b); }
        let link = |a: usize, b: usize| Link { a: a as u32, b: b as u32, ab: if s.barred(a, b) { INF } else { s.d(a, b) }, ba: if s.barred(b, a) { INF } else { s.d(b, a) }, rc: -1.0, seen: 0,
            req: s.locked.iter().map(|&e| if e == (a, b) || SYM && e == (b, a) { 1 } else if e == (b, a) { 2 } else { 0 }).max().unwrap_or(0) };
        let tidy = |pairs: &mut Vec<(u32, u32)>| { pairs.sort_unstable(); pairs.dedup(); pairs.iter().map(|&(a, b)| link(a as usize, b as usize)).filter(|l| l.ab < INF || l.ba < INF).collect::<Vec<_>>() };
        let mut links = tidy(&mut pairs);
        let mut p = vec![0.0; if SYM { n } else { 2 * n }];
        let mut bound = 0.0f64;
        let (mut iters, mut round) = (self.o.root_iters, 0);
        let fresh = self.again.is_none();
        if let Some((q, b)) = self.again.take() { (p, bound, iters) = (q, b, self.o.root_iters / 4); }
        if fresh && !SYM && self.o.assignment > 0 {
            p = duals(s);
            // The assignment's value bounds every tour. `least` repairs rounding that left a reduced cost below 0.
            let least = (0..n * n).filter(|k| k / n != k % n && !s.barred(k / n, k % n)).map(|k| s.d(k / n, k % n) + p[k / n] + p[n + k % n]).fold(0.0, f64::min);
            bound = (-p.iter().sum::<f64>() + n as f64 * least - 16.0 * n as f64 * f64::EPSILON * p.iter().map(|x| x.abs()).sum::<f64>()).max(0.0);
            // 1: start the ascent from the assignment's prices, 2: from those and from 0, and keep the better
            if self.o.assignment == 2 {
                let (mut l, mut q) = (links.clone(), vec![0.0; 2 * n]);
                let a = self.ascend(&mut links, &mut p, self.o.root_iters, 1.0, self.o.root_patience, 0.0);
                if !a.is_some_and(|a| self.reached(a)) && self.ascend(&mut l, &mut q, self.o.root_iters, 1.0, self.o.root_patience, 0.0) > a { p = q; }
            }
        }
        if fresh { for (i, x) in p.iter_mut().enumerate() { *x += self.o.tilt * self.cost / n as f64 * (i * 7919 % 13) as f64; } } // tests only: prices that do not add up to 0
        loop {
            self.ascend(&mut links, &mut p, iters, if iters == self.o.root_iters && (SYM || self.o.assignment < 2) { 1.0 } else { 0.1 }, self.o.root_patience, 0.0);
            let Some(v) = self.w.tree(&links, &p) else { panic!("the start tour is in the list") };
            // Compare every pair with the tree.
            let w = &mut self.w;
            let (x, margin) = (w.special, w.margin);
            let above: Vec<f64> = (0..n).map(|v| if w.via[v] == NONE { -INF } else { w.key[w.via[v] as usize] }).collect();
            let mut high = vec![0.0; n];
            let mut mark = vec![usize::MAX; n];
            let (mut keep, mut missing, mut full): (Vec<(u32, u32)>, Vec<(u32, u32)>, bool) = (vec![], vec![], false);
            let floor = v - margin;
            let fails = |k: f64, m: f64| reached(s, self.cost, floor + (k - m) - 8.0 * f64::EPSILON * (k.abs() + if m.is_finite() { m.abs() } else { 0.0 }));
            let kab = |a: usize, b: usize| if s.barred(a, b) { INF } else { s.d(a, b) + (p[a] + p[if SYM { b } else { n + b }]) };
            // City `x` against all others.
            let (mut o, mut i) = (EMPTY, EMPTY);
            for y in (0..n).filter(|&y| y != x) { put(&mut o, (kab(x, y), y as u32, 0)); if !SYM { put(&mut i, (kab(y, x), y as u32, 0)); } }
            let in_pair = |y: usize| w.pair.iter().any(|&(l, _)| (links[l as usize].a as usize, links[l as usize].b as usize) == (x.min(y), x.max(y)));
            if SYM {
                let m = w.pair.iter().filter(|e| links[e.0 as usize].req == 0).map(|&(l, _)| w.ab[l as usize]).fold(-INF, f64::max);
                for y in (0..n).filter(|&y| y != x) {
                    let k = kab(x, y);
                    if in_pair(y) { keep.push((x.min(y) as u32, x.max(y) as u32)); } else if k < m { missing.push((x.min(y) as u32, x.max(y) as u32)); } else if !fails(k, m) { keep.push((x.min(y) as u32, x.max(y) as u32)); }
                }
            } else {
                let q = pair(&o, &i).0;
                if q < w.pair_key { for e in o.iter().chain(&i) { if e.1 != NONE { missing.push((x.min(e.1 as usize) as u32, x.max(e.1 as usize) as u32)); } } }
                for y in (0..n).filter(|&y| y != x) {
                    let only = |k: f64| [(k, y as u32, 0), (INF, NONE, NONE)];
                    if in_pair(y) || !fails(pair(&only(kab(x, y)), &i).0, w.pair_key) || !fails(pair(&o, &only(kab(y, x))).0, w.pair_key) { keep.push((x.min(y) as u32, x.max(y) as u32)); }
                }
            }
            for a in (0..n).filter(|&a| a != x) {
                // Dearest free edge between a and every other city: first up to the root, then down in tree order.
                let (mut v, mut m) = (a, -INF);
                high[a] = -INF; mark[a] = a;
                while w.parent[v] != NONE { m = m.max(above[v]); v = w.parent[v] as usize; high[v] = m; mark[v] = a; }
                for &v in &w.order { let v = v as usize; if mark[v] != a { high[v] = high[w.parent[v] as usize].max(above[v]); } }
                for b in a + 1..n {
                    if b == x { continue; }
                    let k = if SYM { s.d(a, b) + (p[a] + p[b]) } else { kab(a, b).min(kab(b, a)) };
                    let m = high[b];
                    if k > m && fails(k, m) { continue; }
                    let joined = w.parent[a] == b as u32 || w.parent[b] == a as u32;
                    if k < m && !joined { missing.push((a as u32, b as u32)); }
                    if keep.len() < self.o.max_links { keep.push((a as u32, b as u32)); } else { full = true; }
                }
                if a % 256 == 0 && self.begin.elapsed().as_secs_f64() > self.o.seconds { return (links, p, bound, false); }
            }
            for &(a, b) in &s.locked { keep.push((a.min(b) as u32, a.max(b) as u32)); }
            let have = pairs.len();
            if !missing.is_empty() { pairs.extend_from_slice(&missing); pairs.sort_unstable(); pairs.dedup(); }
            if pairs.len() == have { // nothing missing: the bound holds
                bound = bound.max(v);
                if self.reached(bound) { return (links, p, bound, true); }
                if full { return (links, p, bound, false); }
                if self.o.eliminate { pairs = keep; } else { pairs = (0..n as u32).flat_map(|a| (a + 1..n as u32).map(move |b| (a, b))).collect(); }
                return (tidy(&mut pairs), p, bound, true);
            }
            links = tidy(&mut pairs);
            // New prices make other links go missing, endlessly where many costs tie. With fixed prices this ends.
            round += 1;
            iters = if round < 4 { self.o.root_iters / 4 } else { 0 };
        }
    }
    /// The cheaper direction of a link at these prices.
    fn flip(&self, l: &Link, p: &[f64]) -> bool { !SYM && l.ba + (p[l.b as usize] + p[self.s.n + l.a as usize]) < l.ab + (p[l.a as usize] + p[self.s.n + l.b as usize]) }
    fn pick(&self, links: &[Link], p: &[f64]) -> Option<usize> {
        let n = self.s.n;
        let mut live = vec![0u32; 2 * n];
        for l in links { let (a, b) = (l.a as usize, l.b as usize); if SYM { live[a] += 1; live[b] += 1; } else { if l.ab < INF { live[a] += 1; live[n + b] += 1; } if l.ba < INF { live[b] += 1; live[n + a] += 1; } } }
        let w = &self.w;
        let score = |l: &Link| -> (f64, f64) {
            let (a, b) = (l.a as usize, l.b as usize);
            let flip = self.flip(l, p);
            match self.o.rule {
                0 => ((w.out[a].max(w.into[b]).max(w.out[b]).max(w.into[a])) as f64, 0.0), // city with the most edges (ticket 08)
                1 => { let k = if SYM { live[a].min(live[b]) } else if flip { live[b].min(live[n + a]) } else { live[a].min(live[n + b]) }; (-(k as f64), l.rc) } // EnforceSparse
                2 => (l.rc, 0.0), // EnforceMaxRC
                _ => (-(l.seen as f64 / (self.o.iters - self.o.iters / 2) as f64 - 0.5).abs(), l.rc), // Shutler
            }
        };
        (0..links.len()).filter(|&i| links[i].req == 0 && (links[i].rc >= 0.0 || self.o.rule == 3 && links[i].seen > 0)).max_by(|&i, &j| score(&links[i]).partial_cmp(&score(&links[j])).unwrap())
    }
    /// Rule 4: try the links Shutler's rule likes best, a few ascent steps on both sides, and take the one that
    /// raises both bounds most. Some(true): the two parts are in `self.pair`. Some(false): one side was impossible, so the
    /// other was adopted and the part must be looked at again. None: nothing is left in it.
    fn probe(&mut self, z: &mut Node, changed: usize) -> Option<bool> {
        let mut c: Vec<usize> = (0..z.links.len()).filter(|&i| z.links[i].req == 0 && (z.links[i].rc >= 0.0 || z.links[i].seen > 0)).collect();
        let late = (self.o.iters - self.o.iters / 2) as f64;
        let key = |i: usize| ((z.links[i].seen as f64 / late - 0.5).abs(), -z.links[i].rc);
        c.sort_by(|&i, &j| key(i).partial_cmp(&key(j)).unwrap());
        c.truncate(self.o.cands);
        let mut best = -1.0;
        for i in c {
            let flip = self.flip(&z.links[i], &z.p);
            let mut side = |yes: bool| -> Option<Node> {
                let mut q = Node { links: z.links.clone(), p: z.p.clone(), bound: z.bound };
                let l = &mut q.links[i];
                if yes { l.req = 1 + flip as u8; if !SYM { if flip { l.ab = INF } else { l.ba = INF } } } else if flip { l.ba = INF } else { l.ab = INF }
                self.propagate(&mut q.links)?;
                q.bound = self.ascend(&mut q.links, &mut q.p, self.o.probe, self.o.step, self.o.patience, z.bound)?;
                if self.reached(q.bound) { None } else { Some(q) }
            };
            match (side(true), side(false)) {
                (None, None) => return None,
                (Some(q), None) | (None, Some(q)) => { *z = q; return Some(false); }
                (Some(y), Some(n)) => {
                    let least = 1e-6 * self.cost;
                    let s = (y.bound - z.bound).max(least) * (n.bound - z.bound).max(least);
                    if s > best { best = s; self.pair = Some((y, n)); }
                }
            }
        }
        // No free link in the 1-tree: it is all required, and was scored if it is a tour.
        if best < 0.0 { return if changed > 0 { Some(false) } else { None }; }
        Some(true)
    }
    fn run(mut self) -> Outcome {
        let mut nodes = 0u64;
        'again: loop {
        let first = self.cost;
        let (links, p, bound, whole_graph) = self.root();
        let (count, root_s) = (links.len(), self.begin.elapsed().as_secs_f64());
        let done = |z: &Self, nodes, low: f64, proven| Outcome { tour: z.tour.clone(), cost: z.cost, proven, nodes, trees: z.w.trees, root: bound, links: count, root_s,
            bound: if proven { if z.s.whole { z.cost } else { z.cost - 1e-9 * z.cost } } else { (if z.s.whole { low.ceil() } else { low }).min(z.cost) } };
        if self.reached(bound) { return done(&self, nodes + 1, bound, true); }
        if !whole_graph { return done(&self, nodes + 1, bound, false); }
        let prices = p.clone();
        let mut open = vec![Node { links, p, bound }];
        let mut last: Option<Vec<f64>> = None;
        'node: while let Some(mut z) = open.pop() {
            // Gap to the root bound halved: start over, since far more links can go now. From the same prices, unless the old
            // incumbent was so bad that they are useless (near 1e9, say).
            if self.cost - bound < 0.5 * (first - bound) && !self.late() {
                if self.cost > 0.9 * first { self.again = Some((prices, bound)); }
                continue 'again;
            }
            if self.reached(z.bound) { assert!(!self.holds(&z.links), "closed a part with the optimal tour"); continue; }
            if nodes >= self.o.max_nodes || self.late() { open.push(z); break; }
            nodes += 1;
            if self.o.keep && let Some(p) = &last { z.p.copy_from_slice(p); }
            let holds = self.holds(&z.links);
            if self.propagate(&mut z.links).is_none() { assert!(!holds, "dropped the optimal tour"); continue; }
            let mut round = 0;
            loop {
                let holds = self.holds(&z.links);
                let Some(v) = self.ascend(&mut z.links, &mut z.p, self.o.iters, self.o.step, self.o.patience, z.bound) else { assert!(!holds, "no tree, but a tour"); continue 'node };
                z.bound = v;
                last = Some(z.p.clone());
                if self.reached(z.bound) { assert!(!self.holds(&z.links), "closed a part with the optimal tour"); continue 'node; }
                let holds = self.holds(&z.links);
                let changed = self.filter(&mut z.links, &z.p).and_then(|a| self.propagate(&mut z.links).map(|b| a + b));
                assert!(!holds || changed.is_some() && self.holds(&z.links), "filtered the optimal tour");
                let Some(changed) = changed else { continue 'node };
                round += 1;
                if self.o.rule == 4 && !(changed > 0 && round < self.o.rounds) {
                    match self.probe(&mut z, changed) { Some(true) => {} Some(false) => continue, None => continue 'node }
                    let (yes, no) = self.pair.take().unwrap();
                    open.push(no);
                    open.push(yes);
                    continue 'node;
                }
                match self.pick(&z.links, &z.p) {
                    None if changed == 0 => continue 'node, // everything in the 1-tree is required, and it was scored if it is a tour
                    None => {}
                    Some(_) if changed > 0 && round < self.o.rounds => {}
                    Some(i) => {
                        let flip = self.flip(&z.links[i], &z.p);
                        let mut without = Node { links: z.links.clone(), p: z.p.clone(), bound: z.bound };
                        if flip { without.links[i].ba = INF } else { without.links[i].ab = INF }
                        z.links[i].req = 1 + flip as u8;
                        if !SYM { if flip { z.links[i].ab = INF } else { z.links[i].ba = INF } }
                        open.push(without);
                        open.push(z);
                        continue 'node;
                    }
                }
            }
        }
        let proven = open.is_empty();
        let low = open.iter().map(|o| o.bound).fold(INF, f64::min);
        return done(&self, nodes, low, proven);
        }
    }
}

/// Dual prices of the assignment problem (Hungarian method), negated: with them the first 1-tree is worth at least the assignment.
fn duals(s: &Instance) -> Vec<f64> {
    let n = s.n;
    let big = (0..n * n).map(|k| s.d(k / n, k % n)).fold(0.0, f64::max) * 2.0 + 1.0;
    let c = |i: usize, j: usize| if i == j || s.barred(i, j) { big } else { s.d(i, j) };
    let (mut u, mut v, mut p, mut way) = (vec![0.0; n + 1], vec![0.0; n + 1], vec![0usize; n + 1], vec![0usize; n + 1]);
    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0;
        let (mut minv, mut used) = (vec![INF; n + 1], vec![false; n + 1]);
        loop {
            used[j0] = true;
            let (i0, mut delta, mut j1) = (p[j0], INF, 0);
            for j in 1..=n { if !used[j] {
                let cur = c(i0 - 1, j - 1) - u[i0] - v[j];
                if cur < minv[j] { minv[j] = cur; way[j] = j0; }
                if minv[j] < delta { delta = minv[j]; j1 = j; }
            } }
            for j in 0..=n { if used[j] { u[p[j]] += delta; v[j] -= delta; } else { minv[j] -= delta; } }
            j0 = j1;
            if p[j0] == 0 { break; }
        }
        while j0 != 0 { let j1 = way[j0]; p[j0] = p[j1]; j0 = j1; }
    }
    u[1..].iter().chain(&v[1..]).map(|x| -x).collect()
}

/// `known`: an optimal tour, for tests only. No part that contains it may be closed or bounded wrongly.
pub fn solve(s: &Instance, start: Vec<usize>, o: &Opts, known: Option<&[usize]>) -> Outcome {
    let (n, cost) = (s.n, s.cost(&start));
    if n < 3 { return Outcome { tour: start, cost, bound: cost, proven: true, nodes: 0, trees: 0, root: cost, links: 0, root_s: 0.0 }; }
    let known = known.map(|t| ((0..n).map(|i| (t[i], t[(i + 1) % n])).collect(), s.cost(t)));
    let top = if o.old_margin { s.c.iter().cloned().fold(1e-300, f64::max) } else { 0.0 };
    if s.symmetric { Search::<true> { s, o, w: Work::new(n, top), tour: start, cost, begin: Instant::now(), known, pair: None, again: None }.run() }
    else { Search::<false> { s, o, w: Work::new(n, top), tour: start, cost, begin: Instant::now(), known, pair: None, again: None }.run() }
}
