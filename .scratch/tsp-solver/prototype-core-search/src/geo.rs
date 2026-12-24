//! k-d tree with deletion, candidate lists, starting tours, space-filling curve.
use crate::{Cost, Priced, Rng};

pub struct Kd {
    pts: Vec<[f64; 2]>,
    idx: Vec<u32>,
    at: Vec<u32>, // city -> leaf node
    nodes: Vec<Node>,
}
struct Node { lo: [f64; 2], hi: [f64; 2], a: u32, b: u32, kids: [u32; 2], up: u32, alive: u32 }

impl Kd {
    pub fn new(pts: &[[f64; 2]], subset: Vec<u32>) -> Kd {
        let mut k = Kd { pts: pts.to_vec(), at: vec![0; pts.len()], nodes: vec![], idx: subset };
        let n = k.idx.len();
        k.build(0, n, u32::MAX);
        k
    }
    fn build(&mut self, a: usize, b: usize, up: u32) -> u32 {
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for &i in &self.idx[a..b] {
            for x in 0..2 {
                lo[x] = lo[x].min(self.pts[i as usize][x]);
                hi[x] = hi[x].max(self.pts[i as usize][x]);
            }
        }
        let me = self.nodes.len() as u32;
        self.nodes.push(Node { lo, hi, a: a as u32, b: b as u32, kids: [u32::MAX; 2], up, alive: (b - a) as u32 });
        if b - a <= 6 {
            for &i in &self.idx[a..b] { self.at[i as usize] = me; }
        } else {
            let ax = if hi[0] - lo[0] > hi[1] - lo[1] { 0 } else { 1 };
            let m = (b - a) / 2;
            let pts = &self.pts;
            self.idx[a..b].select_nth_unstable_by(m, |&p, &q| pts[p as usize][ax].total_cmp(&pts[q as usize][ax]));
            let l = self.build(a, a + m, me);
            let r = self.build(a + m, b, me);
            self.nodes[me as usize].kids = [l, r];
        }
        me
    }
    pub fn delete(&mut self, c: u32) {
        let mut v = self.at[c as usize];
        let nd = &mut self.nodes[v as usize];
        let (a, last) = (nd.a as usize, (nd.a + nd.alive - 1) as usize);
        let p = (a..=last).find(|&p| self.idx[p] == c).unwrap();
        self.idx.swap(p, last); // alive cities stay in front of their leaf
        while v != u32::MAX { self.nodes[v as usize].alive -= 1; v = self.nodes[v as usize].up; }
    }
    /// The k nearest alive cities to `c` (optionally only in one quadrant), as sorted (dist^2, city).
    pub fn near(&self, c: u32, k: usize, quad: Option<u8>, out: &mut Vec<(f64, u32)>) {
        out.clear();
        if k > 0 { self.visit(0, c, self.pts[c as usize], k, quad, out); }
    }
    fn visit(&self, v: u32, c: u32, p: [f64; 2], k: usize, quad: Option<u8>, out: &mut Vec<(f64, u32)>) {
        let nd = &self.nodes[v as usize];
        if nd.alive == 0 || (out.len() == k && self.box2(v, p) >= out[k - 1].0) { return; }
        if let Some(q) = quad {
            let outside = |x: usize, bit: u8| if q & bit != 0 { nd.hi[x] < p[x] } else { nd.lo[x] >= p[x] }; // `>` went through all cities with the same x or y (tickets 18, 21)
            if outside(0, 1) || outside(1, 2) { return; }
        }
        if nd.kids[0] == u32::MAX {
            for &i in &self.idx[nd.a as usize..(nd.a + nd.alive) as usize] {
                if i == c { continue; }
                let (x, y) = (self.pts[i as usize][0] - p[0], self.pts[i as usize][1] - p[1]);
                if let Some(q) = quad && (x >= 0.0) as u8 | ((y >= 0.0) as u8) << 1 != q { continue; }
                let d = x * x + y * y;
                if out.len() < k || d < out[k - 1].0 {
                    if out.len() == k { out.pop(); }
                    let at = out.partition_point(|e| e.0 <= d);
                    out.insert(at, (d, i));
                }
            }
        } else {
            let [l, r] = nd.kids;
            let (l, r) = if self.box2(l, p) <= self.box2(r, p) { (l, r) } else { (r, l) };
            self.visit(l, c, p, k, quad, out);
            self.visit(r, c, p, k, quad, out);
        }
    }
    fn box2(&self, v: u32, p: [f64; 2]) -> f64 {
        let nd = &self.nodes[v as usize];
        let f = |x: usize| (nd.lo[x] - p[x]).max(p[x] - nd.hi[x]).max(0.0);
        f(0) * f(0) + f(1) * f(1)
    }
}

/// Position of every city along a Hilbert curve; returns the cities in curve order.
pub fn hilbert(pts: &[[f64; 2]]) -> Vec<u32> {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in pts { for x in 0..2 { lo[x] = lo[x].min(p[x]); hi[x] = hi[x].max(p[x]); } }
    let s = 65535.0 / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-300);
    let mut key: Vec<(u64, u32)> = pts.iter().enumerate().map(|(i, p)| {
        let (mut x, mut y) = (((p[0] - lo[0]) * s) as u64, ((p[1] - lo[1]) * s) as u64);
        let (mut d, mut b) = (0u64, 1u64 << 15);
        while b > 0 {
            let (rx, ry) = ((x & b != 0) as u64, (y & b != 0) as u64);
            d += b * b * ((3 * rx) ^ ry);
            if ry == 0 {
                if rx == 1 { x = 65535 - x; y = 65535 - y; }
                std::mem::swap(&mut x, &mut y);
            }
            b >>= 1;
        }
        (d, i as u32)
    }).collect();
    key.sort_unstable();
    key.into_iter().map(|k| k.1).collect()
}

/// Candidates per city, padded to `k` entries, sorted by cost: `q` per quadrant, the rest nearest.
pub fn candidates<D: Cost>(d: &D, pts: &[[f64; 2]], k: usize, q: usize) -> Vec<(f64, u32)> {
    let kd = Kd::new(pts, (0..pts.len() as u32).collect());
    let mut all = Vec::with_capacity(pts.len() * k);
    let (mut buf, mut set) = (vec![], Vec::<u32>::new());
    for c in 0..pts.len() as u32 {
        set.clear();
        if q > 0 {
            for quad in 0..4 {
                kd.near(c, q, Some(quad), &mut buf);
                set.extend(buf.iter().map(|e| e.1));
            }
        }
        if set.len() < k {
            kd.near(c, k, None, &mut buf);
            for e in &buf { if set.len() < k && !set.contains(&e.1) { set.push(e.1); } }
        }
        push_row(d, c, &set, k, &mut all);
    }
    all
}
pub fn push_row<D: Cost>(d: &D, c: u32, set: &[u32], k: usize, all: &mut Vec<(f64, u32)>) {
    let from = all.len();
    all.extend(set.iter().map(|&x| (d.d(c, x), x)));
    all[from..].sort_by(|a, b| a.0.total_cmp(&b.0));
    all.truncate(from + k);
    all.resize(from + k, (f64::INFINITY, c)); // padding stops every gain test
}

pub fn find(uf: &mut [u32], mut x: u32) -> u32 {
    while uf[x as usize] != x { uf[x as usize] = uf[uf[x as usize] as usize]; x = uf[x as usize]; }
    x
}

/// Greedy edge matching from the candidate lists; leftover fragment ends are matched in rounds.
/// `z`: a dummy city that is left out until one path is left, or u32::MAX. (ticket 17)
pub fn greedy<D: Cost>(d: &D, pts: Option<&[[f64; 2]]>, cand: &[(f64, u32)], k: usize, z: u32) -> Vec<u32> {
    let n = d.n();
    let none = u32::MAX;
    let mut adj = vec![[none; 2]; n];
    let mut uf: Vec<u32> = (0..n as u32).collect();
    let mut parts = n;
    let mut join = |a: u32, b: u32, adj: &mut Vec<[u32; 2]>, uf: &mut Vec<u32>| {
        if adj[a as usize][1] != none || adj[b as usize][1] != none { return; }
        let (x, y) = (find(uf, a), find(uf, b));
        if x == y { return; }
        uf[x as usize] = y;
        for (p, q) in [(a, b), (b, a)] {
            let s = (adj[p as usize][0] != none) as usize;
            adj[p as usize][s] = q;
        }
        parts -= 1;
    };
    if D::LOCKS { for (a, b) in d.locks() { join(a, b, &mut adj, &mut uf); } }
    let mut es: Vec<(f64, u32, u32)> = (0..n * k).filter_map(|i| {
        let (c, (w, x)) = ((i / k) as u32, cand[i]);
        (w.is_finite() && c != z && x != z && (c < x || !cand[x as usize * k..][..k].iter().any(|e| e.1 == c))).then_some((w, c, x))
    }).collect();
    loop {
        es.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(_, a, b) in &es { join(a, b, &mut adj, &mut uf); }
        es.clear();
        let ends: Vec<u32> = (0..n as u32).filter(|&c| adj[c as usize][1] == none && c != z).collect();
        for &e in &ends { find(&mut uf, e); }
        let roots: Vec<u32> = ends.iter().map(|&e| find(&mut uf, e)).collect();
        if roots.iter().all(|&r| r == roots[0]) { break; }
        if let Some(pts) = pts.filter(|_| ends.len() > 50) {
            let kd = Kd::new(pts, ends.clone());
            let mut buf = vec![];
            for (i, &e) in ends.iter().enumerate() {
                kd.near(e, 6, None, &mut buf);
                es.extend(buf.iter().filter(|b| find(&mut uf, b.1) != roots[i]).map(|b| (d.d(e, b.1), e, b.1)));
            }
            if !es.is_empty() { continue; }
        }
        // Few ends left, or no geometry: each end's cheapest partners in other fragments.
        for (i, &e) in ends.iter().enumerate() {
            let mut row: Vec<_> = ends.iter().enumerate().filter(|(j, _)| roots[*j] != roots[i]).map(|(_, &f)| (d.d(e, f), e, f)).collect();
            // With locks, an end's second choice may be a forbidden edge, taken once its first choice is gone. (ticket 14)
            let most = if D::LOCKS { 1 } else { 6 };
            if row.len() > most { row.select_nth_unstable_by(most - 1, |a, b| a.0.total_cmp(&b.0)); row.truncate(most); }
            es.extend(row);
        }
    }
    let start = (0..n as u32).find(|&c| adj[c as usize][1] == none && c != z).unwrap_or(0);
    let (mut t, mut prev, mut c) = (Vec::with_capacity(n), none, start);
    loop {
        t.push(c);
        let [a, b] = adj[c as usize];
        let nx = if a != prev { a } else { b };
        if nx == none && t.len() < n { t.push(z); }
        if nx == none || t.len() == n { return t; }
        (prev, c) = (c, nx);
    }
}

pub fn nearest_city(pts: &[[f64; 2]], rng: &mut Rng) -> Vec<u32> {
    let mut kd = Kd::new(pts, (0..pts.len() as u32).collect());
    let (mut c, mut buf) = (rng.below(pts.len()) as u32, vec![]);
    let mut t = vec![c];
    while t.len() < pts.len() {
        kd.delete(c);
        kd.near(c, 1, None, &mut buf);
        c = buf[0].1;
        t.push(c);
    }
    t
}

/// Cheapest insertion, or 2-regret insertion. Cached best two positions, about O(n^2).
pub fn insertion<D: Cost>(d: &D, regret: bool, rng: &mut Rng) -> Vec<u32> {
    let n = d.n();
    let first = rng.below(n) as u32;
    let mut next = vec![u32::MAX; n];
    let second = (0..n as u32).filter(|&c| c != first).min_by(|&a, &b| d.d(first, a).total_cmp(&d.d(first, b))).unwrap();
    next[first as usize] = second;
    next[second as usize] = first;
    let mut inside = vec![first, second];
    let cost = |c: u32, a: u32, b: u32| d.d(a, c) + d.d(c, b) - d.d(a, b);
    type Two = [(f64, u32); 2];
    let add = |s: &mut Two, e: (f64, u32)| if e.0 < s[0].0 { s[1] = s[0]; s[0] = e } else if e.0 < s[1].0 { s[1] = e };
    let empty: Two = [(f64::INFINITY, u32::MAX); 2];
    let scan = |c: u32, inside: &[u32], next: &[u32]| { let mut s = empty; for &a in inside { add(&mut s, (cost(c, a, next[a as usize]), a)); } s };
    let mut out: Vec<(u32, Two)> = (0..n as u32).filter(|&c| next[c as usize] == u32::MAX).map(|c| (c, scan(c, &inside, &next))).collect();
    while !out.is_empty() {
        let key = |s: &Two| if regret { s[0].0 - s[1].0 } else { s[0].0 };
        let i = (0..out.len()).min_by(|&i, &j| key(&out[i].1).total_cmp(&key(&out[j].1)).then(out[i].1[0].0.total_cmp(&out[j].1[0].0))).unwrap();
        let (x, s) = out.swap_remove(i);
        let a = s[0].1;
        let b = next[a as usize];
        next[a as usize] = x;
        next[x as usize] = b;
        inside.push(x);
        for (c, s) in &mut out {
            if s[0].1 == a || s[1].1 == a { *s = scan(*c, &inside, &next); }
            else { add(s, (cost(*c, a, x), a)); add(s, (cost(*c, x, b), x)); }
        }
    }
    let mut t = vec![first];
    while t.len() < n { t.push(next[*t.last().unwrap() as usize]); }
    t
}

/// Rows for a dummy city, the last one (ticket 17): its own row gets the first of `rank`, and it joins the rows of the
/// cities picked by `who`, if need be in place of their dearest candidate.
pub fn add_dummy<D: Cost>(d: &D, rows: &mut Vec<(f64, u32)>, k: usize, rank: &[u32], who: impl Fn(usize) -> bool) {
    let z = d.n() as u32 - 1;
    for c in (0..z as usize).filter(|&c| who(c)) {
        let row = &mut rows[c * k..][..k];
        row[k - 1] = (d.d(c as u32, z), z);
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let own: Vec<u32> = rank.iter().copied().filter(|&x| !d.locked(x, z)).take(k).collect();
    push_row(d, z, &own, k, rows);
}

/// Kruskal's joins on edges sorted by cost: the cities listed so that every part it ever joined is one stretch, and per part how much
/// dearer the edge that joins it to the rest is than its own dearest edge, its first place and its size. (tickets 18, 21)
fn parts(n: usize, es: &[(f64, u32, u32, f64)], locks: &[(u32, u32)]) -> (Vec<u32>, Vec<(f64, u32, u32)>) {
    let (mut uf, mut size, mut last, mut next): (Vec<u32>, _, _, _) = ((0..n as u32).collect(), vec![1u32; n], vec![f64::INFINITY; n], vec![u32::MAX; n]);
    let (mut head, mut tail, mut out) = (uf.clone(), uf.clone(), vec![]);
    for (k, a, b) in locks.iter().map(|&(a, b)| (f64::INFINITY, a, b)).chain(es.iter().map(|e| (e.0, e.1, e.2))) {
        let (x, y) = (find(&mut uf, a) as usize, find(&mut uf, b) as usize);
        if x == y { continue; }
        for z in [x, y] { if size[z] > 1 && k > last[z] { out.push((k - last[z], head[z], size[z])); } }
        next[tail[y] as usize] = head[x]; tail[y] = tail[x]; uf[x] = y as u32; size[y] += size[x]; last[y] = k;
    }
    let (mut list, mut rank) = (Vec::with_capacity(n), vec![0u32; n]);
    for r in 0..n { if uf[r] == r as u32 { let mut c = head[r]; while c != u32::MAX { rank[c as usize] = list.len() as u32; list.push(c); c = next[c as usize]; } } }
    head.clear();
    for p in &mut out { p.1 = rank[p.1 as usize]; }
    (list, out)
}

/// Subgradient ascent with minimum spanning trees on a sparse graph (ticket 13). `weight` > 0: clusters get steps of their own, as large
/// as the edge that joins them to the rest, like one big city (ticket 18). Returns the priced costs and,
/// per city, its `keep` sparse neighbours with the smallest alpha.
pub fn prices<D: Cost>(d: D, sparse: &[(f64, u32)], kw: usize, keep: usize, iters: usize, seconds: f64, step: f64, decay: f64, weight: f64) -> (Priced<D>, Vec<Vec<u32>>) {
    let n = d.n();
    let locks = d.locks();
    let mut es: Vec<(f64, u32, u32, f64)> = (0..sparse.len()).filter_map(|i| {
        let (c, (w, x)) = ((i / kw) as u32, sparse[i]);
        (w.is_finite() && (c < x || !sparse[x as usize * kw..][..kw].iter().any(|e| e.1 == c))).then_some((w, c, x, w))
    }).collect();
    // A dummy city may be joined to every other one. (ticket 17)
    if D::DUMMY { es.extend((0..n as u32 - 1).map(|x| (0.0, x, n as u32 - 1, 0.0))); }
    // Union by size without path compression: heights stay below log2 n and the link weights answer path maxima.
    let (mut up, mut w_up, mut size) = (vec![0u32; n], vec![0.0; n], vec![0u32; n]);
    let mut tree = |es: &mut Vec<(f64, u32, u32, f64)>, pi: &[f64], deg: &mut [i32]| -> (f64, Vec<u32>, Vec<f64>) {
        for e in es.iter_mut() { e.0 = e.3 + pi[e.1 as usize] + pi[e.2 as usize]; }
        es.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for i in 0..n { up[i] = i as u32; size[i] = 1; deg[i] = 0; w_up[i] = f64::INFINITY; }
        let mut sum = 0.0;
        for &(a, b) in &locks { up[a as usize] = b; w_up[a as usize] = f64::NEG_INFINITY; size[b as usize] = 2; deg[a as usize] = 1; deg[b as usize] = 1; sum += pi[a as usize] + pi[b as usize]; }
        for e in es.iter() {
            let (mut x, mut y) = (e.1, e.2);
            while up[x as usize] != x { x = up[x as usize]; }
            while up[y as usize] != y { y = up[y as usize]; }
            if x == y { continue; }
            if size[x as usize] > size[y as usize] { std::mem::swap(&mut x, &mut y); }
            up[x as usize] = y; w_up[x as usize] = e.0; size[y as usize] += size[x as usize];
            deg[e.1 as usize] += 1; deg[e.2 as usize] += 1;
            sum += e.0;
        }
        (sum - 2.0 * pi.iter().sum::<f64>(), up.clone(), w_up.clone())
    };
    let (mut pi, mut deg, mut old) = (vec![0.0; n], vec![0i32; n], vec![2i32; n]);
    let t0 = std::time::Instant::now();
    let mut mst = None;
    if D::DUMMY { // all its edges are free: without a price it would be joined to every city
        let much = 1e3 * es.iter().fold(1.0, |m: f64, e| m.max(e.3));
        pi[n - 1] = much;
        let (b, _, w) = tree(&mut es, &pi, &mut deg);
        mst = Some(b + much);
        pi[n - 1] = w.into_iter().filter(|&x| x < much).fold(0.0, f64::max); // the longest edge of the other cities' tree
    }
    let (first, ..) = tree(&mut es, &pi, &mut deg);
    let iters = iters.min((seconds / t0.elapsed().as_secs_f64()) as usize);
    let mean = mst.unwrap_or(first) / n as f64;
    let (mut best, mut best_pi) = (first, pi.clone());
    let (list, groups) = if weight > 0.0 { parts(n, &es, &locks) } else { (vec![], vec![]) };
    let (mut sums, mut shift) = (vec![0.0; n + 1], vec![0.0; n + 1]);
    for i in 0..iters {
        let t = step * mean * decay.powf(i as f64 / iters as f64);
        if weight > 0.0 {
            for (j, &c) in list.iter().enumerate() { let c = c as usize; sums[j + 1] = sums[j] + 0.7 * (deg[c] - 2) as f64 + 0.3 * (old[c] - 2) as f64; }
            shift.fill(0.0);
            for &(k, l, size) in &groups { let (l, r) = (l as usize, (l + size) as usize); let by = t / mean * weight * k * (sums[r] - sums[l]).clamp(-1.0, 1.0); shift[l] += by; shift[r] -= by; }
            let mut now = 0.0;
            for (j, &c) in list.iter().enumerate() { now += shift[j]; pi[c as usize] += now; }
        }
        for c in 0..n { pi[c] += t * (0.7 * (deg[c] - 2) as f64 + 0.3 * (old[c] - 2) as f64); }
        if D::DUMMY { pi[n - 1] -= t * (0.7 * (deg[n - 1] - 5).max(0) as f64 + 0.3 * (old[n - 1] - 5).max(0) as f64); } // one jump would be too high to come down from
        old.copy_from_slice(&deg);
        let (b, ..) = tree(&mut es, &pi, &mut deg);
        if b > best { best = b; best_pi.copy_from_slice(&pi); }
    }
    // Whole multiples of a power of two add up without rounding when the costs are whole numbers.
    let g = if mean > 0.0 { 2f64.powi(mean.log2().floor() as i32 - 16) } else { 1.0 }; // mean 0: all cities in one place (ticket 17)
    for p in &mut best_pi { *p = (*p / g).round() * g; }
    let (_, up, w_up) = tree(&mut es, &best_pi, &mut deg);
    let path_max = |mut a: u32, mut b: u32| { // link weights grow towards the root
        let mut m = f64::NEG_INFINITY;
        while a != b { if w_up[a as usize] <= w_up[b as usize] { m = m.max(w_up[a as usize]); a = up[a as usize]; } else { m = m.max(w_up[b as usize]); b = up[b as usize]; } }
        m
    };
    let mut rows = vec![Vec::<(f64, f64, u32)>::new(); n];
    for e in &es { let al = e.0 - path_max(e.1, e.2); rows[e.1 as usize].push((al, e.0, e.2)); rows[e.2 as usize].push((al, e.0, e.1)); }
    let sets = rows.into_iter().map(|mut r| { r.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))); r.truncate(keep); r.into_iter().map(|x| x.2).collect() }).collect();
    eprintln!("ascent: {iters} rounds in {:.3} s, tree {first:.0} -> {best:.0}, leaves/branches {}", t0.elapsed().as_secs_f64(), deg.iter().filter(|&&x| x != 2).count());
    (Priced { d, pi: best_pi }, sets)
}
