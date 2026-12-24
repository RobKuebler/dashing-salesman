//! PROTOTYPE for ticket 18, throwaway: lower bounds for large instances.
//!
//!     proto-bound FILE.tsp|FILE.mat [--rounds 100] [--parts 2] [--check kd|rows] [--start S] [--end E] ... | selftest [1|2|3]
//!
//! 1. Subgradient ascent on city prices with spanning trees on a sparse graph. Its tree value is NOT a valid bound.
//! 2. Check of all pairs of cities against the tree. Pairs that would make it cheaper join the graph, until none is left.
//! 3. Value of that tree plus its closing edges, minus a margin for rounding.
mod asym;
mod test;
use std::time::Instant;

pub const INF: f64 = f64::INFINITY;
pub const NONE: u32 = u32::MAX;

/// Coordinates (`m` empty) or a matrix. Metric 0 plain, 1 rounded, 2 rounded up.
#[derive(Clone)]
pub struct Inst { pub n: usize, pub pts: Vec<[f64; 2]>, pub m: Vec<f64>, pub metric: u8, pub sym: bool, pub whole: bool }
#[inline(always)]
fn len(x: f64, y: f64, metric: u8) -> f64 {
    let d = (x * x + y * y).sqrt();
    match metric { 0 => d, 1 => (d + 0.5) as i64 as f64, _ => { let t = d as i64 as f64; if t < d { t + 1.0 } else { t } } }
}
impl Inst {
    pub fn plane(pts: Vec<[f64; 2]>, metric: u8) -> Inst { Inst { n: pts.len(), pts, m: vec![], metric, sym: true, whole: metric > 0 } }
    pub fn matrix(n: usize, m: Vec<f64>) -> Inst {
        let sym = (0..n).all(|a| (a + 1..n).all(|b| m[a * n + b] == m[b * n + a]));
        let whole = m.iter().all(|x| x.fract() == 0.0);
        Inst { n, pts: vec![], m, metric: 0, sym, whole }
    }
    #[inline(always)]
    pub fn d(&self, a: usize, b: usize) -> f64 {
        if self.pts.is_empty() { return self.m[a * self.n + b]; }
        len(self.pts[a][0] - self.pts[b][0], self.pts[a][1] - self.pts[b][1], self.metric)
    }
}

/// k-d tree whose leaves hold consecutive city numbers: cities are renumbered in its order. The left child of v is v + 1.
struct Node { lo: [f64; 2], hi: [f64; 2], low: f64, a: u32, b: u32, right: u32, rmin: u32, rmax: u32 }
pub struct Kd { nodes: Vec<Node> }
impl Kd {
    /// Sorts the cities into tree order.
    pub fn new(c: &mut [([f64; 2], u32)]) -> Kd { let mut k = Kd { nodes: vec![] }; k.build(c, 0); k }
    fn build(&mut self, c: &mut [([f64; 2], u32)], from: u32) {
        let (mut lo, mut hi) = ([INF; 2], [-INF; 2]);
        for (p, _) in c.iter() { for x in 0..2 { lo[x] = lo[x].min(p[x]); hi[x] = hi[x].max(p[x]); } }
        let me = self.nodes.len();
        self.nodes.push(Node { lo, hi, low: 0.0, a: from, b: from + c.len() as u32, right: NONE, rmin: 0, rmax: 0 });
        if c.len() <= 6 { return; }
        let ax = (hi[1] - lo[1] > hi[0] - lo[0]) as usize;
        let m = c.len() / 2;
        c.select_nth_unstable_by(m, |p, q| p.0[ax].total_cmp(&q.0[ax]));
        let (l, r) = c.split_at_mut(m);
        self.build(l, from);
        self.nodes[me].right = self.nodes.len() as u32;
        self.build(r, from + m as u32);
    }
    /// The k nearest cities to `c`, optionally in one quadrant only, as (dist^2, city).
    fn near(&self, v: usize, pts: &[[f64; 2]], c: u32, k: usize, quad: Option<u8>, out: &mut Vec<(f64, u32)>) {
        let (nd, p) = (&self.nodes[v], pts[c as usize]);
        if out.len() == k && self.gap2(v, p) >= out[k - 1].0 { return; }
        if let Some(q) = quad {
            let outside = |x: usize, bit: u8| if q & bit != 0 { nd.hi[x] < p[x] } else { nd.lo[x] >= p[x] };
            if outside(0, 1) || outside(1, 2) { return; }
        }
        if nd.right == NONE {
            for i in nd.a..nd.b {
                let (x, y) = (pts[i as usize][0] - p[0], pts[i as usize][1] - p[1]);
                if i == c || quad.is_some_and(|q| (x >= 0.0) as u8 | ((y >= 0.0) as u8) << 1 != q) { continue; }
                let d = x * x + y * y;
                if out.len() < k || d < out[k - 1].0 {
                    if out.len() == k { out.pop(); }
                    out.insert(out.partition_point(|e| e.0 <= d), (d, i));
                }
            }
        } else {
            let (l, r) = (v + 1, nd.right as usize);
            let (l, r) = if self.gap2(l, p) <= self.gap2(r, p) { (l, r) } else { (r, l) };
            self.near(l, pts, c, k, quad, out);
            self.near(r, pts, c, k, quad, out);
        }
    }
    fn off(&self, v: usize, p: [f64; 2]) -> [f64; 2] { let nd = &self.nodes[v]; [0, 1].map(|x| (nd.lo[x] - p[x]).max(p[x] - nd.hi[x]).max(0.0)) }
    fn gap2(&self, v: usize, p: [f64; 2]) -> f64 { let [x, y] = self.off(v, p); x * x + y * y }
    /// Lowest price and range of ranks below every node.
    fn refresh(&mut self, p: &[f64], rank: &[u32]) {
        for v in (0..self.nodes.len()).rev() {
            let r = self.nodes[v].right;
            let (low, rmin, rmax) = if r == NONE {
                let cs = self.nodes[v].a as usize..self.nodes[v].b as usize;
                (p[cs.clone()].iter().cloned().fold(INF, f64::min), *rank[cs.clone()].iter().min().unwrap(), *rank[cs].iter().max().unwrap())
            } else {
                let (x, y) = (&self.nodes[v + 1], &self.nodes[r as usize]);
                (x.low.min(y.low), x.rmin.min(y.rmin), x.rmax.max(y.rmax))
            };
            let nd = &mut self.nodes[v];
            (nd.low, nd.rmin, nd.rmax) = (low, rmin, rmax);
        }
    }
    /// Cheapest edge from `a` to a city whose rank is outside l..r, if cheaper than `best`.
    /// The bound of a box goes through the same rounded steps as the key of an edge. Each step is monotone, so the bound never
    /// exceeds the computed key of an edge into the box, and no pair is skipped because of rounding.
    fn leave(&self, v: usize, q: &Query, best: &mut (f64, u32)) {
        let nd = &self.nodes[v];
        if nd.right == NONE {
            for b in nd.a as usize..nd.b as usize {
                if (q.l..q.r).contains(&q.rank[b]) { continue; }
                let k = len(q.pts[b][0] - q.at[0], q.pts[b][1] - q.at[1], q.metric) + (q.pa + q.p[b]);
                if k < best.0 { *best = (k, b as u32); }
            }
            return;
        }
        let low = |v: usize| {
            let nd = &self.nodes[v];
            if nd.rmin >= q.l && nd.rmax < q.r { return INF; }
            let [x, y] = self.off(v, q.at);
            len(x, y, q.metric) + (q.pa + nd.low)
        };
        let (l, r) = (v + 1, nd.right as usize);
        let (mut x, mut y) = ((low(l), l), (low(r), r));
        if y.0 < x.0 { std::mem::swap(&mut x, &mut y); }
        if x.0 < best.0 { self.leave(x.1, q, best); }
        if y.0 < best.0 { self.leave(y.1, q, best); }
    }
}
struct Query<'a> { pts: &'a [[f64; 2]], p: &'a [f64], rank: &'a [u32], metric: u8, at: [f64; 2], pa: f64, l: u32, r: u32 }

/// An edge of the sparse graph: key = cost + (p[a] + p[b]). Asymmetric: `b` is n + the city entered, and the prices of
/// leaving and entering are separate. Symmetric: `b` is the city itself.
#[derive(Clone, Copy)]
pub struct Edge { k: f64, c: f64, a: u32, b: u32 }
type Two = [(f64, u32); 2]; // cheapest two at a city: key, edge
const EMPTY: Two = [(INF, NONE); 2];
fn put(t: &mut Two, e: (f64, u32)) { if e.0 < t[0].0 { t[1] = t[0]; t[0] = e; } else if e.0 < t[1].0 { t[1] = e; } }

#[derive(Clone, Debug)]
pub struct Opts { pub rounds: usize, pub parts: usize, pub step: f64, pub decay: f64, pub local: bool, pub near: usize, pub quad: usize, pub rows: bool, pub path: bool, pub start: Option<usize>, pub end: Option<usize>, pub assignment: bool, pub seconds: f64, pub filter: bool, pub verbose: bool, pub skip_check: bool, pub audit: bool, pub multi: f64, pub weight: f64, pub clamp: f64, pub skew: bool, pub close: bool }
impl Default for Opts { fn default() -> Self { Opts { rounds: 100, parts: 2, step: 1.0, decay: 0.003, local: false, near: 8, quad: 2, rows: false, path: false, start: None, end: None, assignment: true, seconds: INF, filter: true, verbose: false, skip_check: false, audit: false, multi: 1.0, weight: 0.2, clamp: 1.0, skew: false, close: true } } }
#[derive(Debug, Default, Clone)]
pub struct Report { pub bound: f64, pub value: f64, pub sparse: f64, pub margin: f64, pub margin08: f64, pub assignment: f64, pub edges: usize, pub passes: usize, pub missing: usize, pub rounds: usize, pub lists_s: f64, pub ascent_s: f64, pub check_s: f64, pub assign_s: f64, pub total_s: f64, pub error: f64 }

struct Work { n: usize, off: usize, up: Vec<u32>, size: Vec<u32>, deg: Vec<i32>, pick: Vec<Edge>, two: Vec<Two>, light: Vec<Edge>, heavy: Vec<Edge>, cut: f64, cost: f64, special: usize }
fn root(up: &[u32], mut x: u32) -> u32 { while up[x as usize] != x { x = up[x as usize]; } x }
impl Work {
    fn new(n: usize, off: usize) -> Work { Work { n, off, up: vec![0; n], size: vec![0; n], deg: vec![0; n + off], pick: vec![], two: vec![], light: vec![], heavy: vec![], cut: INF, cost: 0.0, special: 0 } }
    fn join(&mut self, heavy: bool) {
        let v = std::mem::take(if heavy { &mut self.heavy } else { &mut self.light });
        for e in &v {
            let (mut x, mut y) = (root(&self.up, e.a), root(&self.up, e.b - self.off as u32));
            if x == y { continue; }
            if self.size[x as usize] > self.size[y as usize] { std::mem::swap(&mut x, &mut y); }
            self.up[x as usize] = y; self.size[y as usize] += self.size[x as usize];
            self.deg[e.a as usize] += 1; self.deg[e.b as usize] += 1;
            self.pick.push(*e);
            if self.pick.len() == self.n - 1 { break; }
        }
        *(if heavy { &mut self.heavy } else { &mut self.light }) = v;
    }
    /// Cheapest spanning tree of the sparse graph (Kruskal), chosen edges in order of their keys.
    /// Edges above `cut` are sorted only if they still join two parts: most are not.
    fn tree(&mut self, es: &[Edge], p: &[f64], filter: bool) {
        self.light.clear(); self.heavy.clear(); self.pick.clear();
        self.deg.fill(0); self.size.fill(1);
        for (i, u) in self.up.iter_mut().enumerate() { *u = i as u32; }
        for e in es {
            let e = Edge { k: e.c + (p[e.a as usize] + p[e.b as usize]), ..*e };
            if !filter || e.k <= self.cut { self.light.push(e); } else { self.heavy.push(e); }
        }
        let by = |a: &Edge, b: &Edge| a.k.total_cmp(&b.k);
        self.light.sort_unstable_by(by);
        self.join(false);
        if self.pick.len() < self.n - 1 {
            let (up, off) = (&self.up, self.off as u32);
            self.heavy.retain(|e| root(up, e.a) != root(up, e.b - off));
            self.heavy.sort_unstable_by(by);
            self.join(true);
        }
        assert!(self.pick.len() == self.n - 1, "sparse graph not connected");
        self.cut = self.pick[self.pick.len() * 9 / 10].k;
    }
    /// Closes the tree to a relaxed tour and returns its value without prices. `exact`: all edges at the city left out.
    ///
    /// Path: an invented city is joined to the end and the start at no cost, and is the one left out of the tree. So neither
    /// a locked edge nor a dummy city appears anywhere, only one more edge at the two ends.
    /// Round trip: any leaf can be left out. Take the one whose two edges cost most.
    fn close(&mut self, s: &Inst, es: &[Edge], p: &[f64], o: &Opts, exact: bool) -> f64 {
        let (n, off) = (self.n, self.off);
        self.cost = self.pick.iter().map(|e| e.c).sum();
        if o.path {
            let mut ends = [EMPTY; 2]; // cheapest cities to end at (left towards the invented city) and to start from
            for x in 0..n {
                if o.end.is_none_or(|e| e == x) { put(&mut ends[0], (p[x], x as u32)); }
                if o.start.is_none_or(|e| e == x) { put(&mut ends[1], (p[off + x], x as u32)); }
            }
            let mut best = (INF, 0, 0);
            for x in ends[0] { for y in ends[1] { if x.1 != y.1 && x.1 != NONE && y.1 != NONE && x.0 + y.0 < best.0 { best = (x.0 + y.0, x.1, y.1); } } }
            self.deg[best.1 as usize] += 1; self.deg[off + best.2 as usize] += 1;
        } else {
            self.two.clear(); self.two.resize(n + off, EMPTY);
            for (i, e) in es.iter().enumerate() { let k = e.c + (p[e.a as usize] + p[e.b as usize]); put(&mut self.two[e.a as usize], (k, i as u32)); put(&mut self.two[e.b as usize], (k, i as u32)); }
            let leaf = |deg: &[i32], x: usize| if off == 0 { deg[x] == 1 } else { deg[x] + deg[n + x] == 1 };
            let mut via = vec![NONE; n];
            for (i, e) in self.pick.iter().enumerate() { for c in [e.a as usize, e.b as usize - off] { if leaf(&self.deg, c) { via[c] = i as u32; } } }
            // Best way to join city x to the rest: (key, edges).
            let other = |e: &Edge, x: usize| if e.a as usize == x { e.b - off as u32 } else { e.a };
            let ways = |two: &[Two], es: &[Edge], x: usize| -> (f64, u32, u32) {
                if off == 0 { return (two[0][0].0 + two[0][1].0, two[0][0].1, two[0][1].1); }
                let mut r = (INF, NONE, NONE);
                for a in two[0] { for b in two[1] { if a.1 != NONE && b.1 != NONE && other(&es[a.1 as usize], x) != other(&es[b.1 as usize], x) && a.0 + b.0 < r.0 { r = (a.0 + b.0, a.1, b.1); } } }
                r
            };
            let mut top = (-INF, 0);
            for x in 0..n {
                if via[x] == NONE { continue; }
                let w = ways(&[self.two[x], self.two[if off == 0 { x } else { n + x }]], es, x).0 - self.pick[via[x] as usize].k;
                if w.is_finite() && w > top.0 { top = (w, x); }
            }
            let x = if top.0 == -INF { via.iter().position(|v| *v != NONE).unwrap() } else { top.1 };
            self.special = x;
            // The city left out must see all its edges, not only those of the sparse graph.
            let all: Vec<Edge> = (0..n).filter(|&y| y != x).flat_map(|y| {
                let e = |a: usize, b: usize| Edge { c: s.d(a, b), k: s.d(a, b) + (p[a] + p[off + b]), a: a as u32, b: (off + b) as u32 };
                [Some(e(x, y)), (off > 0).then(|| e(y, x))]
            }).flatten().take(if exact { usize::MAX } else { 0 }).collect();
            let (mut two, es) = if exact { ([EMPTY; 2], &all[..]) } else { ([self.two[x], self.two[if off == 0 { x } else { n + x }]], es) };
            if exact { for (i, e) in all.iter().enumerate() { put(&mut two[(off > 0 && e.a as usize != x) as usize], (e.k, i as u32)); } }
            let w = ways(&two, es, x);
            if w.1 == NONE || w.2 == NONE { return -INF; } // only on a sparse graph
            let v = self.pick[via[x] as usize];
            self.cost -= v.c; self.deg[v.a as usize] -= 1; self.deg[v.b as usize] -= 1;
            for i in [w.1, w.2] { let e = es[i as usize]; self.cost += e.c; self.deg[e.a as usize] += 1; self.deg[e.b as usize] += 1; }
        }
        let want = self.want();
        self.cost + self.deg.iter().zip(p).map(|(&d, x)| x * (d - want) as f64).sum::<f64>()
    }
    fn want(&self) -> i32 { if self.off == 0 { 2 } else { 1 } }
}

/// The tree's cities listed so that every part Kruskal joined is a stretch of the list. The dearest edge on the tree path between
/// two cities is then the largest `gap` between their places. `merges`: key, first place and size of the smaller part.
/// `clusters`: every part whose next joining edge was more than `ratio` times dearer than its dearest edge: how much dearer, first
/// place, size. For a city in nested clusters these differences add up to no more than the last joining edge.
struct Order { list: Vec<u32>, rank: Vec<u32>, gap: Vec<f64>, merges: Vec<(f64, u32, u32)>, clusters: Vec<(f64, u32, u32)> }
fn order(n: usize, off: usize, pick: &[Edge], ratio: f64) -> Order {
    let (mut last, mut clusters) = (vec![INF; if ratio < INF { n } else { 0 }], vec![]);
    let (mut up, mut size, mut head, mut tail): (Vec<u32>, _, Vec<u32>, Vec<u32>) = ((0..n as u32).collect(), vec![1u32; n], (0..n as u32).collect(), (0..n as u32).collect());
    let (mut next, mut after, mut merges) = (vec![NONE; n], vec![INF; n], Vec::with_capacity(n));
    let mut top = 0;
    for e in pick {
        let (mut x, mut y) = (root(&up, e.a) as usize, root(&up, e.b - off as u32) as usize);
        if size[x] > size[y] { std::mem::swap(&mut x, &mut y); }
        merges.push((e.k, head[x], size[x]));
        if ratio < INF {
            for z in [x, y] { if size[z] > 1 && e.k > ratio * last[z] { clusters.push((e.k - last[z], head[z], size[z])); } }
            last[y] = e.k;
        }
        next[tail[y] as usize] = head[x]; after[tail[y] as usize] = e.k;
        tail[y] = tail[x]; up[x] = y as u32; size[y] += size[x];
        top = y;
    }
    let (mut list, mut rank, mut gap) = (Vec::with_capacity(n), vec![0; n], Vec::with_capacity(n));
    let mut c = head[top];
    head.clear();
    while c != NONE { rank[c as usize] = list.len() as u32; list.push(c); gap.push(after[c as usize]); c = next[c as usize]; }
    for m in merges.iter_mut().chain(&mut clusters) { m.1 = rank[m.1 as usize]; }
    Order { list, rank, gap, merges, clusters }
}
/// Pairs that would make the tree cheaper, found with the k-d tree. Two cities were joined by exactly one merge, and there the
/// pair is looked at from its smaller part: that is n log n searches at most, each limited by the merge's key.
fn check_kd(s: &Inst, kd: &mut Kd, p: &[f64], t: &Order) -> Vec<(u32, u32)> {
    kd.refresh(p, &t.rank);
    let mut found = vec![];
    for &(w, l, size) in &t.merges {
        for &a in &t.list[l as usize..(l + size) as usize] {
            let mut best = (w, NONE);
            kd.leave(0, &Query { pts: &s.pts, p, rank: &t.rank, metric: s.metric, at: s.pts[a as usize], pa: p[a as usize], l, r: l + size }, &mut best);
            if best.1 != NONE { found.push((a, best.1)); }
        }
    }
    found
}
/// The same for any instance, one row at a time in quadratic time. At most 5 pairs per row.
fn check_rows(s: &Inst, p: &[f64], t: &Order) -> Vec<(u32, u32)> {
    let (n, off) = (s.n, if s.sym { 0 } else { s.n });
    let (mut found, mut row) = (vec![], vec![]);
    for i in 0..n {
        let a = t.list[i] as usize;
        row.clear();
        let mut look = |j: usize, m: f64| { let b = t.list[j] as usize; let k = s.d(a, b) + (p[a] + p[off + b]); if k < m { row.push((k - m, b as u32)); } };
        let mut m = -INF;
        for j in i + 1..n { m = m.max(t.gap[j - 1]); look(j, m); }
        if !s.sym { m = -INF; for j in (0..i).rev() { m = m.max(t.gap[j]); look(j, m); } }
        if row.len() > 5 { row.select_nth_unstable_by(4, |x, y| x.0.total_cmp(&y.0)); row.truncate(5); }
        found.extend(row.iter().map(|e| (a as u32, e.1)));
    }
    found
}
/// More edges for the sparse graph of a matrix, where no quadrants can point out of a cluster. Seen from a city, Kruskal joined the
/// others in groups. Takes the cheapest edge to each group and keeps the 5 that come relatively closest to replacing a tree edge.
fn rivals(s: &Inst, p: &[f64], t: &Order) -> Vec<(u32, u32)> {
    let (n, off) = (s.n, if s.sym { 0 } else { s.n });
    let unit = 1e-6 * t.gap.iter().filter(|g| g.is_finite()).map(|g| g.abs()).sum::<f64>() / n as f64 + f64::MIN_POSITIVE;
    let (mut found, mut row) = (vec![], vec![]);
    for i in 0..n {
        let a = t.list[i] as usize;
        row.clear();
        for right in [true, false] {
            let (mut m, mut best) = (-INF, (INF, NONE));
            let end = if right { n - i } else { i + 1 };
            for step in 1..end {
                let (j, g) = if right { (i + step, t.gap[i + step - 1]) } else { (i - step, t.gap[i - step]) };
                if g > m { if best.1 != NONE { row.push(((best.0 - m) / (m.abs() + unit), best.1)); } m = g; best = (INF, NONE); }
                let b = t.list[j] as usize;
                let k = s.d(a, b) + (p[a] + p[off + b]);
                if k < best.0 { best = (k, b as u32); }
            }
            if best.1 != NONE { row.push(((best.0 - m) / (m.abs() + unit), best.1)); }
        }
        if row.len() > 5 { row.select_nth_unstable_by(4, |x, y| x.0.total_cmp(&y.0)); row.truncate(5); }
        found.extend(row.iter().map(|e| (a as u32, e.1)));
    }
    found
}

/// Sorts and removes repeated edges.
fn edges(s: &Inst, off: usize, mut pairs: Vec<(u32, u32)>) -> Vec<Edge> {
    if s.sym { for p in &mut pairs { *p = (p.0.min(p.1), p.0.max(p.1)); } }
    pairs.sort_unstable(); pairs.dedup();
    pairs.into_iter().map(|(a, b)| { let c = s.d(a as usize, b as usize); Edge { k: c, c, a, b: off as u32 + b } }).collect()
}

pub fn lower_bound(s: &Inst, o: &Opts) -> Report {
    let (n, begin) = (s.n, Instant::now());
    let mut r = Report::default();
    if n == 1 { return r; }
    if n == 2 && !o.path { r.bound = s.d(0, 1) + s.d(1, 0); return r; }
    assert!(!o.path || o.start.is_none() || o.start != o.end);
    let off = if s.sym { 0 } else { n };
    let mut p = vec![0.0; n + off];
    let mut o = o.clone();
    // Sparse graph. Coordinates: cities renumbered so that neighbours are close in memory.
    let (renumbered, mut kd, mut pairs);
    let mut s = s;
    if !s.pts.is_empty() {
        let mut c: Vec<_> = s.pts.iter().cloned().zip(0..).collect();
        let k = Kd::new(&mut c);
        let place = |x: Option<usize>| x.map(|x| c.iter().position(|e| e.1 as usize == x).unwrap());
        (o.start, o.end) = (place(o.start), place(o.end));
        renumbered = Inst { pts: c.iter().map(|e| e.0).collect(), ..Inst::plane(vec![], s.metric) };
        let pts = &renumbered.pts;
        pairs = Vec::with_capacity(n * o.near.max(4 * o.quad));
        let mut buf = vec![];
        for x in 0..n as u32 {
            for q in 0..4 { if o.quad > 0 { buf.clear(); k.near(0, pts, x, o.quad, Some(q), &mut buf); pairs.extend(buf.iter().map(|e| (x, e.1))); } }
            buf.clear(); k.near(0, pts, x, o.near.min(n - 1), None, &mut buf);
            pairs.extend(buf.iter().map(|e| (x, e.1)));
        }
        kd = Some(k);
        s = Box::leak(Box::new(Inst { n, ..renumbered }));
    } else {
        kd = None;
        if !s.sym && o.assignment {
            let t = Instant::now();
            let (u, v, _) = asym::assignment(n, &s.m);
            p = u.into_iter().chain(v).collect();
            // The assignment's value bounds every tour. `least` repairs rounding that left a reduced cost below 0.
            let least = (0..n).map(|a| (0..n).filter(|&b| b != a).map(|b| s.d(a, b) + (p[a] + p[n + b])).fold(0.0, f64::min)).fold(0.0, f64::min);
            if !o.path { r.assignment = -p.iter().sum::<f64>() + n as f64 * least - 16.0 * n as f64 * f64::EPSILON * p.iter().map(|x| x.abs()).sum::<f64>(); }
            r.assign_s = t.elapsed().as_secs_f64();
        }
        if !s.sym && o.skew { // instead: prices that make the two directions as equal as possible (hidden symmetry, ticket 14)
            p.fill(0.0);
            for a in 0..n { for b in 0..n { let c = s.d(a, b) / (2 * n) as f64; p[a] -= c; p[n + b] += c; } }
            // p[a] holds minus half the mean cost of leaving a, p[n + a] plus half the mean cost of entering it.
            for a in 0..n { let g = p[a] + p[n + a]; p[a] = g; p[n + a] = -g; }
        }
        pairs = vec![];
        let k = o.near.min(n - 1);
        if s.sym {
            let mut row: Vec<(f64, u32)> = vec![];
            for a in 0..n {
                row.clear();
                row.extend((0..n).filter(|&b| b != a).map(|b| (s.d(a, b), b as u32)));
                if k < row.len() { row.select_nth_unstable_by(k - 1, |x, y| x.0.total_cmp(&y.0)); }
                pairs.extend(row[..k].iter().map(|e| (a as u32, e.1)));
            }
        } else {
            let (out, into) = asym::nearest(n, &s.m, &p[..n], &p[n..], k);
            for a in 0..n as u32 { pairs.extend(out[a as usize].iter().map(|e| (a, e.1)).chain(into[a as usize].iter().map(|e| (e.1, a)))); }
        }
    }
    // A sparse graph can fall apart, for example into far clusters. A chain through all cities joins it; the check repairs the cost.
    pairs.extend((1..n as u32).map(|x| (x - 1, x)));
    let mut es = edges(s, off, pairs);
    r.lists_s = begin.elapsed().as_secs_f64() - r.assign_s;

    let mut w = Work::new(n, off);
    if s.pts.is_empty() && o.close {
        let t = Instant::now();
        loop {
            w.tree(&es, &p, o.filter);
            let t = order(n, off, &w.pick, INF);
            let more = check_rows(s, &p, &t);
            r.passes += 1;
            let last = more.is_empty();
            let more = if last { rivals(s, &p, &t) } else { more };
            es = edges(s, off, es.iter().map(|e| (e.a, e.b - off as u32)).chain(more).collect());
            if last { r.passes += 1; break; }
        }
        r.lists_s += t.elapsed().as_secs_f64();
    }
    // Step size: the mean edge of the first tree, or per city the third cheapest edge.
    w.tree(&es, &p, o.filter);
    let mean = w.pick.iter().map(|e| e.c).sum::<f64>() / n as f64;
    let mut scale = vec![mean; n + off];
    if o.local {
        let mut near = vec![[INF; 3]; n + off];
        for e in &es { for x in [e.a, e.b] { let v = &mut near[x as usize]; if e.c < v[2] { v[2] = e.c; v.sort_by(f64::total_cmp); } } }
        for (x, v) in scale.iter_mut().zip(near) { *x = (if v[2] < INF { v[2] } else { mean }).clamp(mean * 0.01, mean * 100.0); }
    }
    if s.pts.is_empty() { // costs may hold a large share that every tour pays: use how much dearer the fifth edge is than the first
        let mut near = vec![[INF; 5]; n + off];
        for e in &es { let k = e.c + (p[e.a as usize] + p[e.b as usize]); for x in [e.a, e.b] { let v = &mut near[x as usize]; if k < v[4] { v[4] = k; v.sort_by(f64::total_cmp); } } }
        let mut v: Vec<f64> = near.iter().filter(|v| v[4] < INF).map(|v| v[4] - v[0]).collect();
        v.sort_by(f64::total_cmp);
        v.truncate(v.len() * 9 / 10);
        let m = v.iter().sum::<f64>() / v.len().max(1) as f64;
        if m > 0.0 { scale.fill(m); }
    }
    // Clusters get steps of their own, as large as the edge that joins them to the rest: a cluster is priced like one big city.
    let groups = if o.multi > 0.0 { order(n, off, &w.pick, o.multi) } else { Order { list: vec![], rank: vec![], gap: vec![], merges: vec![], clusters: vec![] } };
    if o.verbose { eprintln!("{} clusters", groups.clusters.len()); }
    let mut old = vec![0.0; n + off];
    let (mut sums, mut shift) = (vec![0.0; n + 1], vec![0.0; n + 1]);
    let mut done = 0;
    let missing = |s: &Inst, kd: &mut Option<Kd>, p: &[f64], w: &Work| { let t = order(n, off, &w.pick, INF); match kd { Some(k) if !o.rows => check_kd(s, k, p, &t), _ => check_rows(s, p, &t) } };
    let add = |es: &mut Vec<Edge>, more: Vec<(u32, u32)>| { let mut v: Vec<(u32, u32)> = es.iter().map(|e| (e.a, e.b - off as u32)).chain(more).collect(); *es = edges(s, off, std::mem::take(&mut v)); };
    let mut late = false;
    for part in 0..o.parts.max(1) {
        let t = Instant::now();
        if part == 0 && o.seconds < INF {
            // Time budget: one check now shows what the final one will take. Then fit the rounds, because the steps depend on their number.
            w.tree(&es, &p, o.filter);
            let more = missing(s, &mut kd, &p, &w);
            r.missing += more.len(); r.passes += 1;
            add(&mut es, more);
            let check = t.elapsed().as_secs_f64();
            r.check_s += check;
            let t = Instant::now();
            w.tree(&es, &p, o.filter);
            w.close(s, &es, &p, &o, false);
            o.rounds = o.rounds.min(((o.seconds - begin.elapsed().as_secs_f64() - 4.0 * check) / t.elapsed().as_secs_f64()).max(0.0) as usize);
        }
        let last = o.rounds * (part + 1) / o.parts.max(1);
        w.tree(&es, &p, o.filter);
        r.sparse = w.close(s, &es, &p, &o, false);
        let mut good = p.clone();
        while done < last && !late {
            let t = o.step * o.decay.powf(done as f64 / o.rounds as f64);
            let want = w.want();
            if !groups.clusters.is_empty() {
                for from in [0, n] {
                    if from > off { continue; }
                    for (i, &c) in groups.list.iter().enumerate() { let x = from + c as usize; sums[i + 1] = sums[i] + 0.7 * (w.deg[x] - want) as f64 + 0.3 * old[x]; }
                    shift.fill(0.0);
                    for &(k, l, size) in &groups.clusters { let (l, r) = (l as usize, (l + size) as usize); let by = t * o.weight * k * (sums[r] - sums[l]).clamp(-o.clamp, o.clamp); shift[l] += by; shift[r] -= by; }
                    let mut now = 0.0;
                    for (i, &c) in groups.list.iter().enumerate() { now += shift[i]; p[from + c as usize] += now; }
                }
            }
            for x in 0..n + off { let g = (w.deg[x] - want) as f64; p[x] += t * scale[x] * (0.7 * g + 0.3 * old[x]); old[x] = g; }
            w.tree(&es, &p, o.filter);
            let v = w.close(s, &es, &p, &o, false);
            if v > r.sparse { r.sparse = v; good.copy_from_slice(&p); }
            done += 1;
            if o.verbose && done % 100 == 0 { eprintln!("{done} {v:.0} {:.0}", r.sparse); }
            late = begin.elapsed().as_secs_f64() > o.seconds;
        }
        p = good;
        r.ascent_s += t.elapsed().as_secs_f64();
        if part + 1 < o.parts && !late {
            let t = Instant::now();
            w.tree(&es, &p, o.filter);
            let more = missing(s, &mut kd, &p, &w);
            r.missing += more.len(); r.passes += 1;
            add(&mut es, more);
            r.check_s += t.elapsed().as_secs_f64();
        }
    }
    r.rounds = done;
    let t = Instant::now();
    loop {
        w.tree(&es, &p, o.filter);
        if o.skip_check { break; }
        let more = missing(s, &mut kd, &p, &w);
        r.passes += 1; r.missing += more.len();
        if o.verbose { eprintln!("check: {} missing, {:.3} s", more.len(), t.elapsed().as_secs_f64()); }
        if more.is_empty() { break; }
        add(&mut es, more);
    }
    r.value = w.close(s, &es, &p, &o, true);
    r.check_s += t.elapsed().as_secs_f64();
    // Rounding, ticket 16: chosen costs and prices at chosen edges only. Ticket 08, for comparison: largest cost and price.
    let want = w.want() as f64;
    let size = w.cost + w.deg.iter().zip(&p).map(|(&d, x)| x.abs() * (d as f64 - want + 4.0)).sum::<f64>();
    r.margin = 16.0 * (n + 1) as f64 * f64::EPSILON * size;
    let top = if s.pts.is_empty() { s.m.iter().cloned().fold(0.0, f64::max) } else { let (lo, hi) = kd.as_ref().map(|k| (k.nodes[0].lo, k.nodes[0].hi)).unwrap(); len(hi[0] - lo[0], hi[1] - lo[1], s.metric) };
    r.margin08 = 8.0 * (n * n) as f64 * f64::EPSILON * (top + 2.0 * p.iter().fold(0.0f64, |m, x| m.max(x.abs())));
    r.bound = (r.value - r.margin).max(r.assignment).max(0.0);
    if s.whole { r.bound = r.bound.ceil(); }
    r.total_s = begin.elapsed().as_secs_f64();
    if o.audit { r.error = audit(s, &p, &o, w.special, r.value); }
    r.edges = es.len();
    r
}

/// How far `value` is above the one without any rounding, computed in whole multiples of 2^-70: Prim on all pairs, quadratic time.
fn audit(s: &Inst, p: &[f64], o: &Opts, special: usize, value: f64) -> f64 {
    let fix = |x: f64| (x * 2f64.powi(70)) as i128;
    let (n, off) = (s.n, if s.sym { 0 } else { s.n });
    let q: Vec<i128> = p.iter().map(|&x| fix(x)).collect();
    let key = |a: usize, b: usize| fix(s.d(a, b)) + q[a] + q[off + b];
    let far = i128::MAX / 4;
    let (mut left, mut best): (Vec<u32>, Vec<i128>) = ((0..n as u32).filter(|&x| o.path || x as usize != special).collect(), vec![far; n]);
    let mut u = left.pop().unwrap() as usize;
    let mut sum = 0;
    while !left.is_empty() {
        let mut low = (far, 0);
        for (i, &v) in left.iter().enumerate() {
            let v = v as usize;
            let k = if s.sym { key(u, v) } else { key(u, v).min(key(v, u)) };
            if k < best[v] { best[v] = k; }
            if best[v] < low.0 { low = (best[v], i); }
        }
        sum += low.0;
        u = left.swap_remove(low.1) as usize;
    }
    let mut two = [[(far, 0); 2]; 2]; // the city left out: ways to leave and to enter it
    let mut add = |i: usize, e: (i128, usize)| if e.0 < two[i][0].0 { two[i][1] = two[i][0]; two[i][0] = e; } else if e.0 < two[i][1].0 { two[i][1] = e; };
    for y in 0..n {
        if o.path { if o.start.is_none_or(|e| e == y) { add(0, (q[off + y], y)); } if o.end.is_none_or(|e| e == y) { add(1, (q[y], y)); } }
        else if y != special { add(0, (key(special, y), y)); add(1, (key(y, special), y)); }
    }
    sum += two[0].iter().flat_map(|x| two[1].iter().filter(move |y| x.1 != y.1).map(move |y| x.0 + y.0)).min().unwrap();
    sum -= q.iter().sum::<i128>() * if s.sym { 2 } else { 1 };
    (fix(value) - sum) as f64 / 2f64.powi(70)
}

pub struct Rng(pub u64);
impl Rng { pub fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 16 } pub fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize } pub fn unit(&mut self) -> f64 { self.next() as f64 / (1u64 << 48) as f64 } }

fn load(path: &str) -> Inst {
    let text = std::fs::read_to_string(path).unwrap();
    if path.ends_with(".tsp") {
        let metric = if text.contains("CEIL_2D") { 2 } else { assert!(text.contains("EUC_2D")); 1 };
        let at = text.find("NODE_COORD_SECTION").unwrap();
        let pts = text[at..].lines().skip(1).map_while(|l| { let mut f = l.split_whitespace().skip(1).map_while(|x| x.parse::<f64>().ok()); Some([f.next()?, f.next()?]) }).collect();
        return Inst::plane(pts, metric);
    }
    let mut f = text.split_ascii_whitespace();
    let n = f.next().unwrap().parse::<usize>().unwrap();
    f.next();
    let mut m: Vec<f64> = f.take(n * n).map(|x| x.parse().unwrap()).collect();
    assert!(m.len() == n * n);
    for i in 0..n { m[i * n + i] = 0.0; }
    Inst::matrix(n, m)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "selftest" { return test::run(args.get(1).map_or(0, |x| x.parse().unwrap())); }
    let mut o = Opts::default();
    let (mut matrix, mut noise, mut plain, mut free, mut reference) = (false, 0.0, false, false, 0.0);
    let mut i = 1;
    while i < args.len() {
        let v = args[i + 1].as_str();
        let u = || v.parse::<usize>().unwrap();
        let f = || v.parse::<f64>().unwrap();
        match args[i].as_str() {
            "--rounds" => o.rounds = u(), "--parts" => o.parts = u(), "--step" => o.step = f(), "--decay" => o.decay = f(), "--local" => o.local = u() > 0,
            "--near" => o.near = u(), "--quad" => o.quad = u(), "--check" => o.rows = v == "rows", "--assignment" => o.assignment = u() > 0, "--seconds" => o.seconds = f(),
            "--start" => { o.start = Some(u()); o.path = true } "--end" => { o.end = Some(u()); o.path = true } "--free" => { free = u() > 0; }
            "--filter" => o.filter = u() > 0, "--verbose" => o.verbose = u() > 0, "--multi" => o.multi = f(), "--clamp" => o.clamp = f(), "--close" => o.close = u() > 0, "--skew" => o.skew = u() > 0, "--weight" => o.weight = f(), "--audit" => o.audit = u() > 0, "--skip-check" => o.skip_check = u() > 0,
            "--matrix" => matrix = u() > 0, "--noise" => noise = f(), "--plain" => plain = u() > 0, "--ref" => reference = f(),
            x => panic!("{x}"),
        }
        i += 2;
    }
    o.path |= free;
    let mut s = load(&args[0]);
    if plain { s.metric = 0; s.whole = false; }
    if matrix { // the same costs as a matrix; with noise, each direction gets dearer by its own random share
        let (n, mut rng) = (s.n, Rng(88172645463325252));
        let mut m = Vec::with_capacity(n * n);
        for a in 0..n { for b in 0..n { let d = s.d(a, b); m.push(if noise > 0.0 { (d * (1.0 + noise * rng.unit())).round() } else { d }); } }
        s = Inst { n, pts: vec![], m, metric: 0, sym: noise == 0.0, whole: s.whole };
    }
    let r = lower_bound(&s, &o);
    let kb = std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmHWM")).unwrap().split_whitespace().nth(1).unwrap().parse::<f64>().unwrap();
    let name = args[0].rsplit('/').next().unwrap();
    println!("{name} n={} rounds={} parts={} bound={} gap={:.3} sparse={:.0} value={:.3} margin={:.2e} margin08={:.2e} assign={:.0} edges={} passes={} missing={} lists_s={:.3} assign_s={:.3} ascent_s={:.3} check_s={:.3} total_s={:.3} error={:.2e} mb={:.0} args={}",
        s.n, r.rounds, o.parts, r.bound, if reference > 0.0 { 100.0 * (reference / r.bound - 1.0) } else { f64::NAN }, r.sparse, r.value, r.margin, r.margin08, r.assignment, r.edges, r.passes, r.missing, r.lists_s, r.assign_s, r.ascent_s, r.check_s, r.total_s, r.error, kb / 1024.0, args[1..].join(" ").replace(' ', ","));
}
