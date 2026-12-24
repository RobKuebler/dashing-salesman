//! Asymmetric instances without conversion (ticket 14): two views of the original matrix, prices and candidates for them.
use crate::{Cost, geo};
use std::{cmp::Reverse, collections::BinaryHeap};

/// d(a, b) is the arc from a to b, prices already added in. The search never reverses a stretch.
/// Candidate rows: 0..n arcs out of a city, n..2n arcs into it.
pub struct Directed { pub n: usize, pub m: Vec<f64>, pub shift: f64, pub scale: f64 }
impl Cost for Directed {
    const DIRECTED: bool = true;
    fn n(&self) -> usize { self.n }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { unsafe { *self.m.get_unchecked(a as usize * self.n + b as usize) } }
    fn shift(&self) -> f64 { self.shift }
    fn scale(&self) -> Option<f64> { Some(self.scale) }
    fn largest(&self) -> f64 { largest(&self.m) }
}
fn largest(m: &[f64]) -> f64 { m.iter().fold(0.0, |a, x| x.abs().max(a)) }

/// The average of both directions, and half their difference (`skew`), which counts against the tour's better direction.
/// One matrix holds both: averages above the diagonal, differences below.
pub struct Skewed { pub n: usize, pub m: Vec<f64>, g: Vec<f64> }
impl Cost for Skewed {
    const SKEW: bool = true;
    fn n(&self) -> usize { self.n }
    fn largest(&self) -> f64 { largest(&self.m) }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { unsafe { *self.m.get_unchecked(a.min(b) as usize * self.n + a.max(b) as usize) } }
    #[inline(always)] fn skew(&self, a: u32, b: u32) -> f64 { let s = unsafe { *self.m.get_unchecked(a.max(b) as usize * self.n + a.min(b) as usize) }; if a < b { s } else { -s } }
}
impl Skewed {
    /// Every tour's total difference stays the same if a price per city is taken out of the differences.
    /// Returns the largest one left, relative to the mean cost: 0 means symmetric up to prices.
    /// `raw`: leave the differences alone, as a path needs it: there the prices of the two ends would not cancel out. (ticket 17)
    pub fn new(n: usize, mut m: Vec<f64>, raw: bool) -> (Self, f64) {
        let mut g = vec![0.0; n];
        if !raw { for i in 0..n { let mut s = 0.0; for (j, x) in m[i * n..][..n].iter().enumerate() { if i != j { s += x; g[j] -= x; } } g[i] += s; } for x in &mut g { *x /= 2.0 * n as f64; } }
        let (mut worst, mut sum) = (0.0f64, 0.0);
        tiles(n, |i, j| {
            let (x, y) = (m[i * n + j], m[j * n + i]);
            m[i * n + j] = (x + y) / 2.0;
            let mut a = (x - y) / 2.0 - g[i] + g[j];
            if a.abs() < 1e-9 * x.abs().max(y.abs()) { a = 0.0; }
            m[j * n + i] = a;
            worst = worst.max(a.abs()); sum += (x + y) / 2.0;
        });
        (Skewed { n, m, g }, worst / (sum / (n * (n - 1) / 2) as f64))
    }
    /// The matrix `new` was given, up to rounding. (ticket 20)
    pub fn back(self) -> Vec<f64> {
        let Skewed { n, mut m, g } = self;
        tiles(n, |i, j| { let (s, a) = (m[i * n + j], m[j * n + i] + g[i] - g[j]); m[i * n + j] = s + a; m[j * n + i] = s - a; });
        m
    }
}
/// All pairs i < j in small tiles, because m[j][i] runs down a column. (ticket 20)
fn tiles(n: usize, mut f: impl FnMut(usize, usize)) {
    const B: usize = 32;
    for p in (0..n).step_by(B) { for q in (p..n).step_by(B) { for i in p..(p + B).min(n) { for j in q.max(i + 1)..(q + B).min(n) { f(i, j); } } } }
}
/// Is the matrix symmetric once one price per city is taken out? Reads only, and stops at the first pair that says no. (ticket 20)
pub fn hidden(n: usize, m: &[f64]) -> bool {
    let g: Vec<f64> = (0..n).map(|i| m[i * n] - m[i]).collect();
    const B: usize = 64; // tiles: m[j][i] runs down a column
    (0..n).step_by(B).all(|p| (p..n).step_by(B).all(|q| (p..(p + B).min(n)).all(|i| (q.max(i + 1)..(q + B).min(n)).all(|j| {
        let (x, y) = (m[i * n + j], m[j * n + i]);
        ((x - y) - (g[i] - g[j])).abs() <= 1e-9 * x.abs().max(y.abs()).max(g[i].abs()).max(g[j].abs())
    }))))
}
/// Offset-free size of a typical detour: how much dearer the fifth candidate is than the first.
pub fn spread(cand: &[(f64, u32)], k: usize) -> f64 { trimmed(cand.chunks(k).map(|r| r[k.min(5) - 1].0 - r[0].0).filter(|x| x.is_finite()).collect()) }
/// Mean without the largest tenth, so that a few forbidden arcs do not count.
fn trimmed(mut v: Vec<f64>) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let m = mean(&v[..v.len() * 9 / 10]);
    if m > 0.0 { m } else { mean(&v) }
}

type Rows = Vec<Vec<(f64, u32)>>;
/// The k cheapest arcs out of and into every city, with prices. Among equal ones a pseudo-random choice: taking the lowest
/// numbers would send all cities to the same few.
fn nearest(n: usize, m: &[f64], out: &[f64], into: &[f64], k: usize) -> (Rows, Rows) {
    let (mut r, mut c): (Rows, Rows) = (vec![vec![]; n], vec![vec![]; n]);
    let mix = |a: usize, b: usize| ((a * 0x9E37 + b) as u64).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(29).wrapping_mul(0xBF58476D1CE4E5B9);
    let add = |v: &mut Vec<(f64, u32)>, w: f64, y: usize, x: usize| {
        if v.len() == k { let l = v[k - 1]; if w > l.0 || (w == l.0 && mix(y, x) >= mix(y, l.1 as usize)) { return; } v.pop(); }
        let at = v.partition_point(|e| e.0 < w || (e.0 == w && mix(y, e.1 as usize) <= mix(y, x)));
        v.insert(at, (w, x as u32));
    };
    let mut full = vec![f64::INFINITY; n]; // dearest kept arc into each city, once there are k (ticket 20)
    for i in 0..n {
        let mut own = f64::INFINITY;
        for (j, x) in m[i * n..][..n].iter().enumerate() {
            let w = x + out[i] + into[j];
            if (w > own && w > full[j]) || i == j { continue; }
            if w <= own { add(&mut r[i], w, i, j); if r[i].len() == k { own = r[i][k - 1].0; } }
            if w <= full[j] { add(&mut c[j], w, j, i); if c[j].len() == k { full[j] = c[j][k - 1].0; } }
        }
    }
    (r, c)
}

/// Assignment problem on the full matrix, solved on few arcs per city; arcs that turn out too cheap are added until none is
/// left. Returns prices that make every arc cost at least 0, and the bound. After `seconds` it stops with the prices it has;
/// the bound is valid but lower then. (ticket 20)
pub fn assignment(n: usize, m: &[f64], seconds: f64) -> (Vec<f64>, Vec<f64>, f64) {
    let t0 = std::time::Instant::now();
    let big = 3.0 * m.iter().enumerate().filter(|(i, _)| i % (n + 1) != 0).map(|x| *x.1).fold(0.0, f64::max) + 1.0;
    let none = usize::MAX;
    let mut v = vec![f64::INFINITY; n];
    for i in 0..n { for j in 0..n { if i != j { v[j] = v[j].min(m[i * n + j]); } } }
    let (mut arcs, into) = nearest(n, m, &vec![0.0; n], &v.iter().map(|x| -x).collect::<Vec<_>>(), 10.min(n - 1));
    for j in 0..n { for e in into[j].iter().take(5) { arcs[e.1 as usize].push((0.0, j as u32)); } }
    for i in 0..n { arcs[i].sort_unstable_by_key(|e| e.1); arcs[i].dedup_by_key(|e| e.1); for e in &mut arcs[i] { e.0 = m[i * n + e.1 as usize]; } }
    // A first matching on these arcs, completed with the cheapest free partner each, so that the few arcs always hold a full
    // matching. A dear forbidden arc instead sends the prices far off where many cities want the same few. (ticket 20)
    {
        let (mut to, mut from) = (vec![none; n], vec![none; n]);
        for i in 0..n { let j = arcs[i].iter().filter(|e| from[e.1 as usize] == none).min_by(|a, b| (a.0 - v[a.1 as usize]).total_cmp(&(b.0 - v[b.1 as usize]))).map(|e| e.1 as usize); if let Some(j) = j { to[i] = j; from[j] = i; } }
        let mut open: Vec<usize> = (0..n).filter(|&j| from[j] == none).collect();
        for i in 0..n {
            if to[i] != none { continue; }
            let j = match (0..open.len()).filter(|&x| open[x] != i).min_by(|&x, &y| (m[i * n + open[x]] - v[open[x]]).total_cmp(&(m[i * n + open[y]] - v[open[y]]))) {
                Some(x) => open.swap_remove(x),
                None => { // only the city itself is left: trade with another one
                    let r = (0..n).find(|&r| r != i && to[r] != none && to[r] != i).unwrap();
                    let j = to[r];
                    to[r] = i; from[i] = r;
                    arcs[r].push((m[r * n + i], i as u32));
                    open.clear();
                    j
                }
            };
            to[i] = j; from[j] = i;
            arcs[i].push((m[i * n + j], j as u32));
        }
    }
    let mut u: Vec<f64> = (0..n).map(|i| arcs[i].iter().map(|e| e.0 - v[e.1 as usize]).fold(f64::INFINITY, f64::min)).collect();
    let (mut row_of, mut col_of) = (vec![none; n], vec![none; n]);
    let (mut dist, mut pred, mut done) = (vec![f64::INFINITY; n], vec![none; n], vec![false; n]);
    let eps = 1e-9 * big;
    let (mut rounds, mut searches, mut steps) = (0, 0, 0);
    'all: loop {
        rounds += 1;
        for i in 0..n { // free arcs first
            if col_of[i] == none && let Some(e) = arcs[i].iter().find(|e| row_of[e.1 as usize] == none && e.0 - u[i] - v[e.1 as usize] <= eps) { col_of[i] = e.1 as usize; row_of[e.1 as usize] = i; }
        }
        // Jonker and Volgenant's row reduction: an unmatched city takes its cheapest partner and lowers that one's price until the
        // second cheapest is as good; whoever loses the partner goes next. Far cheaper than a search per city. (ticket 20)
        let mut free: Vec<usize> = (0..n).filter(|&i| col_of[i] == none).collect();
        for _ in 0..2 {
            let mut later = vec![];
            for s in free {
                let mut i = s;
                loop {
                    let (mut a, mut b, mut ja, mut jb) = (f64::INFINITY, f64::INFINITY, none, none);
                    for &(c, j) in &arcs[i] { let r = c - v[j as usize]; if r < a { (b, jb, a, ja) = (a, ja, r, j as usize); } else if r < b { (b, jb) = (r, j as usize); } }
                    if b.is_infinite() { later.push(i); break; } // one arc only: leave it to the search
                    let clear = b - a > eps;
                    u[i] = if clear { b } else { a };
                    if clear { v[ja] -= b - a; } else if row_of[ja] != none { ja = jb; }
                    let lost = std::mem::replace(&mut row_of[ja], i);
                    col_of[i] = ja;
                    if lost == none { break; }
                    col_of[lost] = none;
                    steps += 1;
                    if clear && steps < 50 * n { i = lost; } else { later.push(lost); break; }
                }
            }
            free = later;
        }
        for s in 0..n {
            if col_of[s] != none { continue; }
            if searches & 63 == 0 && t0.elapsed().as_secs_f64() > seconds {
                for i in 0..n { u[i] = (0..n).filter(|&j| j != i).map(|j| m[i * n + j] - v[j]).fold(f64::INFINITY, f64::min); }
                break 'all;
            }
            searches += 1;
            let (mut i, mut base, mut seen) = (s, 0.0, vec![]);
            let mut heap = BinaryHeap::new();
            let last = loop {
                for &(c, j) in &arcs[i] {
                    let j = j as usize;
                    let nd = base + (c - u[i] - v[j]).max(0.0);
                    if nd < dist[j] { if dist[j].is_infinite() { seen.push(j); } dist[j] = nd; pred[j] = i; heap.push(Reverse((nd.to_bits(), j))); } // order of bits = order of values for costs >= 0
                }
                let j = loop { let Reverse((_, j)) = heap.pop().unwrap(); if !done[j] { break j; } };
                done[j] = true;
                if row_of[j] == none { break j; }
                i = row_of[j]; base = dist[j];
            };
            let delta = dist[last];
            for &j in &seen { if done[j] && j != last { v[j] += dist[j] - delta; u[row_of[j]] += delta - dist[j]; } }
            u[s] += delta;
            let mut j = last;
            loop { let i = pred[j]; row_of[j] = i; std::mem::swap(&mut col_of[i], &mut j); if i == s { break; } }
            for j in seen { dist[j] = f64::INFINITY; done[j] = false; }
        }
        let mut changed = false;
        for i in 0..n {
            let mut bad: Vec<(f64, u32)> = (0..n).filter(|&j| j != i).map(|j| (m[i * n + j] - v[j] - u[i], j as u32)).filter(|e| e.0 < -eps).collect();
            if bad.is_empty() { continue; }
            bad.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            u[i] += bad[0].0;
            for e in bad.iter().take(12) { arcs[i].push((m[i * n + e.1 as usize], e.1)); }
            row_of[col_of[i]] = none; col_of[i] = none;
            changed = true;
        }
        if !changed { break; }
    }
    eprintln!("assignment: {rounds} rounds, {steps} steps, {searches} searches, {} arcs", arcs.iter().map(Vec::len).sum::<usize>());
    let bound = u.iter().sum::<f64>() + v.iter().sum::<f64>();
    (u.iter().map(|x| -x).collect(), v.iter().map(|x| -x).collect(), bound)
}

/// Undirected spanning tree over arcs: (cost, link weights) as in geo::prices, but every city counts its arcs out and in apart.
struct Tree { up: Vec<u32>, w: Vec<f64>, size: Vec<u32>, dout: Vec<f64>, din: Vec<f64> }
impl Tree {
    fn build(&mut self, es: &mut [(f64, u32, u32, f64)], out: &[f64], into: &[f64]) -> f64 {
        let n = out.len();
        for e in es.iter_mut() { e.0 = e.3 + out[e.1 as usize] + into[e.2 as usize]; }
        es.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for i in 0..n { self.up[i] = i as u32; self.size[i] = 1; self.w[i] = f64::INFINITY; self.dout[i] = 0.0; self.din[i] = 0.0; }
        let (mut sum, mut left) = (0.0, n - 1);
        for e in es.iter() {
            let (mut x, mut y) = (e.1, e.2);
            while self.up[x as usize] != x { x = self.up[x as usize]; }
            while self.up[y as usize] != y { y = self.up[y as usize]; }
            if x == y { continue; }
            if self.size[x as usize] > self.size[y as usize] { std::mem::swap(&mut x, &mut y); }
            self.up[x as usize] = y; self.w[x as usize] = e.0; self.size[y as usize] += self.size[x as usize];
            self.dout[e.1 as usize] += 1.0; self.din[e.2 as usize] += 1.0;
            sum += e.0; left -= 1;
            if left == 0 { break; }
        }
        sum - out.iter().sum::<f64>() - into.iter().sum::<f64>()
    }
    fn path_max(&self, mut a: u32, mut b: u32) -> f64 {
        let mut m = f64::NEG_INFINITY;
        while a != b { if self.w[a as usize] <= self.w[b as usize] { m = m.max(self.w[a as usize]); a = self.up[a as usize]; } else { m = m.max(self.w[b as usize]); b = self.up[b as usize]; } if m.is_infinite() && m > 0.0 { break; } }
        m
    }
}
fn arcs_of(n: usize, m: &[f64], r: &Rows, c: &Rows) -> Vec<(f64, u32, u32, f64)> {
    let mut es: Vec<(u32, u32)> = (0..n).flat_map(|i| r[i].iter().map(move |e| (i as u32, e.1)).chain(c[i].iter().map(move |e| (e.1, i as u32)))).collect();
    es.sort_unstable(); es.dedup();
    es.into_iter().map(|(a, b)| (0.0, a, b, m[a as usize * n + b as usize])).collect()
}
/// Prices apart for leaving and for entering a city, improved by subgradient ascent from the given ones. Returns the tree value.
pub fn ascent(n: usize, m: &[f64], out: &mut Vec<f64>, into: &mut Vec<f64>, rounds: usize, seconds: f64, step: f64, decay: f64) -> f64 {
    let t0 = std::time::Instant::now();
    let (r, c) = nearest(n, m, out, into, 8.min(n - 1));
    let scale = trimmed(r.iter().chain(&c).map(|v| v[v.len().min(5) - 1].0 - v[0].0).collect());
    let mut es = arcs_of(n, m, &r, &c);
    let mut t = Tree { up: vec![0; n], w: vec![0.0; n], size: vec![0; n], dout: vec![0.0; n], din: vec![0.0; n] };
    let first = t.build(&mut es, out, into);
    let (mut po, mut pi, mut top, mut done) = (out.clone(), into.clone(), first, 0);
    let (mut bo, mut bi) = (out.clone(), into.clone());
    let (mut oo, mut oi) = (vec![1.0; n], vec![1.0; n]);
    for x in 0..rounds {
        if t0.elapsed().as_secs_f64() > seconds { break; }
        let s = step * scale * decay.powf(x as f64 / rounds as f64);
        for i in 0..n {
            po[i] += s * (0.7 * (t.dout[i] - 1.0) + 0.3 * (oo[i] - 1.0)); pi[i] += s * (0.7 * (t.din[i] - 1.0) + 0.3 * (oi[i] - 1.0));
            oo[i] = t.dout[i]; oi[i] = t.din[i];
        }
        let b = t.build(&mut es, &po, &pi);
        if b > top { top = b; bo.copy_from_slice(&po); bi.copy_from_slice(&pi); }
        done += 1;
    }
    // On few arcs the prices can run away. Trust them only if the tree is still better with the arcs they made cheap.
    let (r, c) = nearest(n, m, &bo, &bi, 8.min(n - 1));
    es.extend(arcs_of(n, m, &r, &c));
    let real = t.build(&mut es, &bo, &bi);
    let best = if real > first { *out = bo; *into = bi; real } else { first };
    eprintln!("ascent: {done} rounds, tree {first:.0} -> {best:.0} (own arcs {top:.0}), {:.3} s", t0.elapsed().as_secs_f64());
    best
}
pub fn rows(n: usize, m: &[f64], out: &[f64], into: &[f64], k: usize, alpha: usize) -> Vec<(f64, u32)> {
    let (r, c) = nearest(n, m, out, into, (k + 4).min(n - 1));
    let mut sets: [Vec<Vec<(f64, f64, u32)>>; 2] = [vec![vec![]; n], vec![vec![]; n]];
    if alpha > 0 {
        let mut es = arcs_of(n, m, &r, &c);
        let mut t = Tree { up: vec![0; n], w: vec![0.0; n], size: vec![0; n], dout: vec![0.0; n], din: vec![0.0; n] };
        t.build(&mut es, out, into);
        for e in &es { let al = e.0 - t.path_max(e.1, e.2); sets[0][e.1 as usize].push((al, e.0, e.2)); sets[1][e.2 as usize].push((al, e.0, e.1)); }
    }
    let mut all = Vec::with_capacity(2 * n * k);
    for (near, sets) in [&r, &c].into_iter().zip(&mut sets) {
        for i in 0..n {
            sets[i].sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut row: Vec<(f64, u32)> = sets[i].iter().take(alpha.min(k)).map(|e| (e.1, e.2)).collect();
            for e in &near[i] { if row.len() < k && !row.iter().any(|x| x.1 == e.1) { row.push(*e); } }
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            row.resize(k, (f64::INFINITY, i as u32));
            all.extend(row);
        }
    }
    all
}

/// Greedy edge matching with arcs: the cheapest arc whose ends are free and that closes no circle, fragments last.
pub fn greedy<D: Cost>(d: &D, cand: &[(f64, u32)], k: usize) -> Vec<u32> {
    let (n, none) = (d.n(), u32::MAX);
    let (mut next, mut prev, mut uf) = (vec![none; n], vec![none; n], (0..n as u32).collect::<Vec<_>>());
    let mut es: Vec<(f64, u32, u32)> = cand.iter().enumerate().filter(|e| e.1.0.is_finite()).map(|(i, &(w, x))| { let c = (i / k) as u32; if (c as usize) < n { (w, c, x) } else { (w, x, c - n as u32) } }).collect();
    let mut parts = n;
    loop {
        es.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        for &(_, a, b) in &es {
            if parts == 1 { break; }
            let (x, y) = (geo::find(&mut uf, a), geo::find(&mut uf, b));
            if next[a as usize] != none || prev[b as usize] != none || x == y { continue; }
            next[a as usize] = b; prev[b as usize] = a; uf[x as usize] = y; parts -= 1;
        }
        if parts == 1 { break; }
        es.clear();
        let heads: Vec<(u32, u32)> = (0..n as u32).filter(|&c| prev[c as usize] == none).map(|c| (c, geo::find(&mut uf, c))).collect();
        for a in (0..n as u32).filter(|&c| next[c as usize] == none) {
            let ra = geo::find(&mut uf, a);
            let mut row: Vec<_> = heads.iter().filter(|b| b.1 != ra).map(|b| (d.d(a, b.0), a, b.0)).collect();
            if row.len() > 6 { row.select_nth_unstable_by(5, |a, b| a.0.total_cmp(&b.0)); row.truncate(6); }
            es.extend(row);
        }
    }
    let mut c = (0..n as u32).find(|&c| prev[c as usize] == none).unwrap();
    let mut t = vec![c];
    while next[c as usize] != none { c = next[c as usize]; t.push(c); }
    t
}
