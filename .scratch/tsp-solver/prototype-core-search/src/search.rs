//! Evaluate-first k-exchange search (A), write-as-you-go Lin-Kernighan (B), local kicks.
use crate::{Cost, Rng, tour::Tour};
use std::time::Instant;

pub const KM: usize = 12;

#[derive(Clone, Debug)]
pub struct Cfg {
    pub depth: usize, pub tail: usize, pub breadth: Vec<usize>, pub best: bool, pub lk: bool,
    pub kick: String, pub window: usize, pub steps: usize, pub sweep: bool, pub temp: f64, pub local: bool, pub check: bool, pub prof: bool, pub maxkicks: u64,
    /// Cooling window in seconds; None: from the end of the descent to the end of the budget. (ticket 13)
    pub cool: Option<(f64, f64)>, pub descend: bool, pub aim: usize,
    /// Edges longer than `far` mean edges above the city's cheapest candidate are searched with these limits instead. (ticket 13)
    pub far: f64, pub far_breadth: Vec<usize>, pub vary: bool,
    /// Route kicks (ticket 15): share of the time spent on them, repair kicks per route kick, how many nearby long edges to
    /// draw from, random reconnections to choose the cheapest from, and how long (in mean edges) a long edge is.
    pub hop: f64, pub repair: usize, pub hop_near: usize, pub hop_tries: usize, pub long: f64,
    /// Closing the gaps, ticket 01: start temperature of route kicks, if they have their own. It cools like `temp`.
    pub hop_temp: Option<f64>,
    /// Ticket 09. short: longest rewrite the two-level list does in place. fixed: nothing depends on the clock (cooling and
    /// route kicks go by `maxkicks`), so both tour structures follow the same path and only the time differs.
    pub short: usize, pub fixed: bool,
    /// Ticket 14, skewed costs only: a move that loses up to this many `scale` without its skew is still looked at.
    pub slack: f64,
    /// Ticket 17, dummy city only: may kicks walk through it, share of kicks that begin at it, may its edges count as long.
    pub zwalk: bool, pub zkick: f64, pub zhop: bool,
    /// Ticket 21, symmetric only: route kicks judge which edges are long and close together by cost without prices.
    pub rawlong: bool,
}
#[derive(Default, Debug)]
pub struct Stats { pub hops: u64, pub hops_better: u64, pub hops_worse: u64, pub kicks: u64, pub accepted: u64, pub moves: u64, pub evals: u64, pub written: u64, pub undone: u64, pub undo_moves: u64, pub write_ns: u64, pub descent_s: f64, pub descent_cost: f64, pub by_k: [u64; KM + 1], pub search_s: f64, pub long_edges: usize,
    /// Rewrites and cities rewritten, by length: below 2, 4, 8, ...
    pub hist: [(u64, u64); 24] }

pub struct Search<'a, D: Cost, T: Tour> {
    d: &'a D, n: usize, k: usize, cand: &'a [(f64, u32)], cfg: Cfg, pub eps: f64, unit: f64, pub scale: f64,
    pub tour: T,
    lim: [[u8; KM]; 2], deep: [usize; 2], far: usize, queue: Vec<u32>, head: usize, len: usize, queued: Vec<bool>,
    t: [u32; 2 * KM], lp: [u32; KM], left: [bool; KM],
    best_gain: f64, best: ([u32; 2 * KM], usize), long: Vec<u32>, listed: Vec<bool>, touched: Vec<u32>, long_max: usize,
    pub cost: f64, pub st: Stats,
    /// Skewed costs only: acc[i] + off[i >> SB] is the skew of the first i tour edges, for i = n that of the whole tour.
    /// In blocks, so that a move need not touch all later sums. (ticket 20)
    acc: Vec<f64>, off: Vec<f64>,
    /// With `rawlong`: per city its cheapest candidate, without prices.
    near: Vec<f64>,
}

const SB: usize = 7;
impl<'a, D: Cost, T: Tour> Search<'a, D, T> {
    pub fn new(d: &'a D, tour: Vec<u32>, cand: &'a [(f64, u32)], k: usize, cfg: Cfg) -> Self {
        let n = tour.len();
        let cost = crate::length(d, &tour);
        // Rounding error is a few ulps of the largest edge, and no edge exceeds n mean edges: safe to ~1e7 cities.
        let unit = (cost - d.shift()) / n as f64;
        let mut lim = [[0; KM]; 2];
        for (i, &b) in cfg.breadth.iter().enumerate().take(KM) { lim[0][i] = b.min(k) as u8; }
        for (i, &b) in cfg.far_breadth.iter().enumerate().take(KM) { lim[1][i] = b.min(k) as u8; }
        let deep = [cfg.depth, cfg.far_breadth.len() + 1];
        let near = if cfg.rawlong { (0..n).map(|c| cand[c * k..][..k].iter().filter(|e| e.0.is_finite()).map(|e| d.raw(c as u32, e.1)).fold(f64::INFINITY, f64::min)).collect() } else { vec![] };
        let tour = T::new(tour, cfg.short, cfg.fixed);
        Search { d, n, k, cand, cfg, lim, deep, far: 0, eps: (1e-7 * unit).max(1e-12 * d.largest()), unit, scale: unit, tour, queue: vec![0; n], head: 0, len: 0, queued: vec![false; n],
            t: [0; 2 * KM], lp: [0; KM], left: [false; KM],
            best_gain: 0.0, best: ([0; 2 * KM], 0), long: vec![], listed: vec![], touched: vec![], long_max: 0, cost, st: Stats::default(), acc: vec![], off: vec![], near }.with_skew()
    }
    fn with_skew(mut self) -> Self { if D::SKEW { self.acc = vec![0.0; self.n + 1]; self.off = vec![0.0; (self.n >> SB) + 1]; self.reskew(0, self.n); } self }
    #[inline(always)] fn acc(&self, i: usize) -> f64 { self.acc[i] + self.off[i >> SB] }
    /// Add to the sums lo..=hi.
    fn shift_acc(&mut self, lo: usize, hi: usize, by: f64) {
        if by == 0.0 || lo > hi { return; }
        let (a, b) = (lo >> SB, hi >> SB);
        if a == b { for x in &mut self.acc[lo..=hi] { *x += by; } return; }
        for x in &mut self.acc[lo..(a + 1) << SB] { *x += by; }
        for x in &mut self.off[a + 1..b] { *x += by; }
        for x in &mut self.acc[b << SB..=hi] { *x += by; }
    }
    /// Tour positions from..from+len were rewritten: bring `acc` up to date.
    fn reskew(&mut self, from: usize, len: usize) {
        let n = self.n;
        // changed edges, from position i to i + 1: the one before the stretch and all inside it
        let (a, l) = if len >= n { (0, n) } else { ((from + n - 1) % n, len + 1) };
        let parts = if a + l > n { [(0, a + l - n), (a, n)] } else { [(0, 0), (a, a + l)] };
        let mut old_end = 0;
        let mut shift = 0.0;
        for (lo, hi) in parts {
            self.shift_acc(old_end + 1, lo, shift);
            if hi == lo { continue; }
            let was = self.acc(hi);
            let mut sum = self.acc(lo);
            for i in lo..hi { sum += self.d.skew(self.tour.at(i), self.tour.at(if i + 1 == n { 0 } else { i + 1 })); self.acc[i + 1] = sum - self.off[(i + 1) >> SB]; }
            shift = sum - was;
            old_end = hi;
        }
        self.shift_acc(old_end + 1, n, shift);
    }
    /// Skew of the tour after exchanging the k recorded edges, or None if that gives no closed tour.
    fn turned(&self, k: usize) -> Option<f64> {
        if k == 2 && self.left[0] == self.left[1] { return None; }
        let (lps, adj, node) = self.plan(k);
        let mut city = [0; 2 * KM];
        for i in 0..2 * k { city[node[i] as usize] = self.t[i]; }
        let seg = |i: usize| { // from right end 2i+1 to left end 2i+2
            let from = self.acc(lps[i] as usize + 1);
            if i + 1 == k { self.acc(self.n) - from + self.acc(lps[0] as usize) } else { self.acc(lps[i + 1] as usize) - from }
        };
        let (mut e, mut seen, mut sum) = (1usize, 0, 0.0);
        loop {
            if e & 1 == 1 { sum += seg(e / 2); e = if e + 1 == 2 * k { 0 } else { e + 1 }; }
            else { let i = if e == 0 { k - 1 } else { e / 2 - 1 }; sum -= seg(i); e = 2 * i + 1; }
            let f = adj[e] as usize;
            sum += self.d.skew(city[e], city[f]);
            e = f;
            seen += 1;
            if e == 1 { return (seen == k).then_some(sum); }
            if seen >= k { return None; }
        }
    }

    #[inline(always)] fn p(&self, c: u32) -> u32 { self.tour.key(c) }
    #[inline(always)] fn next(&self, c: u32) -> u32 { self.tour.next(c) }
    #[inline(always)] fn prev(&self, c: u32) -> u32 { self.tour.prev(c) }

    fn push(&mut self, c: u32) {
        if !self.listed.is_empty() { self.touched.push(c); }
        if !self.queued[c as usize] {
            self.queued[c as usize] = true;
            let mut i = self.head + self.len;
            if i >= self.n { i -= self.n; }
            self.queue[i] = c;
            self.len += 1;
        }
    }
    fn pop(&mut self) -> Option<u32> {
        if self.len == 0 { return None; }
        let c = self.queue[self.head];
        self.head = if self.head + 1 == self.n { 0 } else { self.head + 1 };
        self.len -= 1;
        self.queued[c as usize] = false;
        Some(c)
    }

    /// Record removed edge number j = (t[2j], t[2j+1]).
    #[inline(always)] fn set(&mut self, j: usize, a: u32, b: u32, a_is_left: bool) {
        self.t[2 * j] = a; self.t[2 * j + 1] = b;
        self.left[j] = a_is_left;
        self.lp[j] = self.p(if a_is_left { a } else { b });
    }
    /// Edge ends numbered by tour order: edge of rank r has left end 2r and right end 2r+1.
    /// Returns the sorted left positions and, for every end, the end it gets joined to.
    #[inline(always)] fn plan(&self, k: usize) -> ([u32; KM], [u8; 2 * KM], [u8; 2 * KM]) {
        let mut ord = [0u8; KM];
        for j in 0..k {
            let mut i = j;
            while i > 0 && self.lp[ord[i - 1] as usize] > self.lp[j] { ord[i] = ord[i - 1]; i -= 1; }
            ord[i] = j as u8;
        }
        let (mut node, mut lps) = ([0u8; 2 * KM], [0u32; KM]);
        for r in 0..k {
            let j = ord[r] as usize;
            lps[r] = self.lp[j];
            let l = self.left[j] as u8;
            node[2 * j] = 2 * r as u8 + 1 - l;
            node[2 * j + 1] = 2 * r as u8 + l;
        }
        let mut adj = [0u8; 2 * KM];
        for i in 0..k {
            let (a, b) = (node[2 * i + 1], node[if i + 1 == k { 0 } else { 2 * i + 2 }]);
            adj[a as usize] = b;
            adj[b as usize] = a;
        }
        (lps, adj, node)
    }
    /// Do the segments form one closed tour after joining the ends?
    #[inline(always)] fn valid(&self, k: usize) -> bool {
        if k == 2 { return self.left[0] != self.left[1]; }
        let (_, adj, _) = self.plan(k);
        let (mut e, mut seen) = (1usize, 0);
        loop {
            // cross the segment that starts at end e, then follow the new edge
            e = if e & 1 == 1 { if e + 1 == 2 * k { 0 } else { e + 1 } } else if e == 0 { 2 * k - 1 } else { e - 1 };
            e = adj[e] as usize;
            seen += 1;
            if e == 1 { return seen == k; }
            if seen >= k { return false; }
        }
    }
    fn write(&mut self, k: usize, ends: &[u32; 2 * KM], lps: &[u32; KM], adj: &[u8; 2 * KM]) {
        let t0 = self.cfg.prof.then(Instant::now);
        let len = self.tour.apply(k, ends, lps, adj);
        if D::SKEW { let (a, l) = self.tour.span(); self.reskew(a, l); }
        self.st.moves += 1;
        self.st.by_k[k] += 1;
        self.st.written += len as u64;
        self.rewrote(t0, len);
    }
    fn undo(&mut self) {
        let t0 = self.cfg.prof.then(Instant::now);
        let span = if D::SKEW { self.tour.span() } else { (0, 0) };
        let len = self.tour.undo();
        if D::SKEW { self.reskew(span.0, span.1); }
        self.st.undone += len as u64;
        self.st.undo_moves += 1;
        self.rewrote(t0, len);
    }
    #[inline(always)] fn rewrote(&mut self, t0: Option<Instant>, len: usize) {
        if let Some(t) = t0 {
            self.st.write_ns += t.elapsed().as_nanos() as u64;
            let h = &mut self.st.hist[len.ilog2() as usize];
            h.0 += 1;
            h.1 += len as u64;
        }
    }
    fn commit(&mut self, k: usize, gain: f64) {
        let (lps, adj, node) = self.plan(k);
        let mut ends = [0; 2 * KM];
        for i in 0..2 * k { ends[node[i] as usize] = self.t[i]; }
        self.write(k, &ends, &lps, &adj);
        self.cost -= gain;
        for i in 0..2 * k { self.push(self.t[i]); }
        if self.cfg.check { self.verify(); }
    }
    pub fn verify(&self) {
        let (n, t) = (self.n, self.tour.order());
        assert_eq!(t.len(), n);
        for (i, &c) in t.iter().enumerate() {
            assert!(self.p(c) == i as u32 && self.tour.at(i) == c && self.next(c) == t[(i + 1) % n] && self.prev(c) == t[(i + n - 1) % n], "broken tour");
        }
        let real = crate::length(self.d, &t);
        assert!((real - self.cost).abs() <= (1e-9 * real.abs().max(1.0)).max(self.eps),  "cost {} but tour is {}", self.cost, real);
        if D::SKEW { let mut s = 0.0; for i in 0..n { s += self.d.skew(t[i], t[(i + 1) % n]); assert!((s - self.acc(i + 1)).abs() < (1e-6 * self.unit.max(1.0)).max(self.eps), "skew sum {i}"); } }
        if D::LOCKS { for (a, b) in self.d.locks() { assert!(self.next(a) == b || self.prev(a) == b, "lock broken"); } }
    }

    // ---- search A: evaluate fully, then write ----
    fn improve(&mut self, t1: u32) -> bool {
        self.best_gain = self.eps;
        self.best.1 = 0;
        for fwd in [true, false] {
            let t2 = if fwd { self.next(t1) } else { self.prev(t1) };
            if D::LOCKS && self.d.locked(t1, t2) { continue; }
            self.set(0, t1, t2, fwd);
            self.far = (self.cfg.far > 0.0 && self.d.d(t1, t2) - self.cand[t1 as usize * self.k].0 > self.cfg.far * self.unit) as usize;
            if self.step(1, self.arc(t1, t2, fwd)) { return true; }
        }
        if self.best.1 > 0 {
            let (t, k) = self.best;
            for j in 0..k { let l = self.next(t[2 * j]) == t[2 * j + 1]; self.set(j, t[2 * j], t[2 * j + 1], l); }
            self.commit(k, self.best_gain);
            return true;
        }
        false
    }
    /// Cost of the edge between x and y, where a directed one runs from x to y if `fwd`.
    #[inline(always)] fn arc(&self, x: u32, y: u32, fwd: bool) -> f64 { if D::DIRECTED && !fwd { self.d.d(y, x) } else { self.d.d(x, y) } }
    fn step(&mut self, k: usize, g: f64) -> bool {
        let last = self.t[2 * k - 1];
        let (nx, pv) = (self.next(last), self.prev(last));
        // directed: the open end is the head of a removed arc if the first one ran forwards, so it needs a new arc in
        let base = (last as usize + if D::DIRECTED && self.left[0] { self.n } else { 0 }) * self.k;
        for i in base..base + self.lim[self.far][k - 1] as usize {
            let (w, c) = unsafe { *self.cand.get_unchecked(i) };
            let g1 = g - w;
            if g1 <= self.eps { break; }
            if if D::DIRECTED { c == if self.left[0] { pv } else { nx } } else { c == nx || c == pv } { continue; }
            for fwd in [true, false] {
                if D::DIRECTED && fwd != self.left[0] { continue; } // the other one would reverse a stretch
                let e = if fwd { self.next(c) } else { self.prev(c) };
                if D::LOCKS && self.d.locked(c, e) { continue; }
                self.set(k, c, e, fwd);
                if self.lp[..k].contains(&self.lp[k]) { continue; }
                let g2 = g1 + self.arc(c, e, fwd);
                let gain = g2 - self.arc(self.t[0], e, fwd);
                if D::SKEW {
                    if gain > self.best_gain - self.cfg.slack * self.scale {
                        self.st.evals += 1;
                        if let Some(w) = self.turned(k + 1) {
                            let gain = gain + w.abs() - self.acc(self.n).abs();
                            if gain > self.best_gain {
                                if !self.cfg.best { self.commit(k + 1, gain); return true; }
                                self.best_gain = gain;
                                self.best = (self.t, k + 1);
                            }
                        }
                    }
                } else if gain > self.best_gain {
                    self.st.evals += 1;
                    if self.valid(k + 1) {
                        if !self.cfg.best { self.commit(k + 1, gain); return true; }
                        self.best_gain = gain;
                        self.best = (self.t, k + 1);
                    }
                }
                if k + 1 < self.deep[self.far] { if self.step(k + 1, g2) { return true; } }
                else if self.cfg.tail > 0 && self.valid(k + 1) && self.follow(k + 1, g2) { return true; }
            }
        }
        false
    }

    /// Lin-Kernighan style tail, still without writing: keep only the valid step with the largest partial gain.
    fn follow(&mut self, k0: usize, mut g: f64) -> bool {
        for k in k0..(k0 + self.cfg.tail).min(KM) {
            let last = self.t[2 * k - 1];
            let (nx, pv) = (self.next(last), self.prev(last));
            let base = last as usize * self.k;
            let mut top = (0.0, 0, 0, false);
            for i in base..base + self.cfg.breadth[0] {
                let (w, c) = unsafe { *self.cand.get_unchecked(i) };
                let g1 = g - w;
                if g1 <= self.eps { break; }
                if c == nx || c == pv { continue; }
                for fwd in [true, false] {
                    let e = if fwd { self.next(c) } else { self.prev(c) };
                    let g2 = g1 + self.d.d(c, e);
                    if g2 <= top.0 || (D::LOCKS && self.d.locked(c, e)) { continue; }
                    self.set(k, c, e, fwd);
                    if self.lp[..k].contains(&self.lp[k]) || !self.valid(k + 1) { continue; }
                    top = (g2, c, e, fwd);
                }
            }
            if top.0 == 0.0 { return false; }
            self.set(k, top.1, top.2, top.3);
            g = top.0;
            let gain = g - self.d.d(top.2, self.t[0]);
            self.st.evals += 1;
            if gain > self.best_gain { self.commit(k + 1, gain); return true; }
        }
        false
    }

    // ---- search B: every trial step is a real 2-exchange on the tour ----
    fn improve_lk(&mut self, t1: u32) -> bool {
        for fwd in [true, false] {
            let t2 = if fwd { self.next(t1) } else { self.prev(t1) };
            let mark = self.tour.mark();
            let mut path = vec![t1, t2];
            let g = self.d.d(t1, t2);
            if let Some((gain, keep)) = self.lk_step(t1, t2, g, 0, &mut path) {
                while self.tour.mark() > mark + keep { self.undo(); }
                self.cost -= gain;
                for i in 0..2 * keep + 2 { self.push(path[i]); }
                if self.cfg.check { self.verify(); }
                return true;
            }
            debug_assert_eq!(self.tour.mark(), mark);
        }
        false
    }
    /// Returns the best closed-up gain and after how many flips it was reached.
    fn lk_step(&mut self, t1: u32, t2: u32, g: f64, lvl: usize, path: &mut Vec<u32>) -> Option<(f64, usize)> {
        if lvl == 50 { return None; }
        let fwd = self.next(t1) == t2;
        let mut opts: Vec<(f64, u32, u32, f64)> = vec![];
        for i in 0..self.k {
            let (w, c) = self.cand[t2 as usize * self.k + i];
            let g1 = g - w;
            if g1 <= self.eps { break; }
            if c == self.next(t2) || c == self.prev(t2) { continue; }
            let e = if fwd { self.prev(c) } else { self.next(c) }; // the side that keeps one closed tour
            // an edge added in this chain may not be removed again
            if (1..path.len() / 2).any(|j| { let (a, b) = (path[2 * j - 1], path[2 * j]); (a, b) == (c, e) || (a, b) == (e, c) }) { continue; }
            let g2 = g1 + self.d.d(c, e);
            opts.push((-(g2), c, e, g2));
        }
        opts.sort_by(|a, b| a.0.total_cmp(&b.0));
        opts.truncate(*[5, 3, 2].get(lvl).unwrap_or(&1));
        for (_, c, e, g2) in opts {
            self.set(0, t1, t2, fwd);
            self.set(1, c, e, !fwd);
            let (mut lps, mut adj) = ([0; KM], [0u8; 2 * KM]);
            let (x, y) = (self.lp[0].min(self.lp[1]), self.lp[0].max(self.lp[1]));
            lps[0] = x; lps[1] = y;
            adj[0] = 2; adj[2] = 0; adj[1] = 3; adj[3] = 1;
            let mut ends = [0; 2 * KM];
            for j in 0..2 { let r = (self.lp[j] != x) as usize; let (a, b) = (self.t[2 * j], self.t[2 * j + 1]); (ends[2 * r], ends[2 * r + 1]) = if self.left[j] { (a, b) } else { (b, a) }; }
            self.write(2, &ends, &lps, &adj);
            path.push(c); path.push(e);
            let gain = g2 - self.d.d(e, t1);
            let deeper = self.lk_step(t1, e, g2, lvl + 1, path);
            match deeper {
                Some(b) if b.0 > gain => return Some(b),
                _ if gain > self.eps => return Some((gain, lvl + 1)),
                _ => {}
            }
            self.undo();
            path.truncate(2 * lvl + 2);
        }
        None
    }

    /// Self-test: with full candidate lists, depth 3 must leave no improving 2-exchange or segment move.
    pub fn missed(&mut self) -> f64 {
        loop {
            let before = self.cost;
            for c in self.tour.order() { self.push(c); }
            self.drain();
            if self.cost == before { break; }
        }
        let (n, t) = (self.n, self.tour.order());
        let mut worst = 0.0f64;
        for i in 0..n {
            let r: Vec<u32> = (0..n).map(|x| t[(x + i) % n]).collect();
            for a in 1..n { for b in a + 1..=n {
                let mut u = r.clone();
                u[a..b].reverse();
                worst = worst.max(self.cost - crate::length(self.d, &u));
                for c in b + 1..=n { // r[..a] | r[a..b] | r[b..c] | r[c..]: swap the middle two, all orientations
                    for f in 0..4 {
                        let (mut x, mut y) = (r[a..b].to_vec(), r[b..c].to_vec());
                        if f & 1 == 1 { x.reverse(); }
                        if f & 2 == 2 { y.reverse(); }
                        let u: Vec<u32> = r[..a].iter().chain(&y).chain(&x).chain(&r[c..]).copied().collect();
                        worst = worst.max(self.cost - crate::length(self.d, &u));
                    }
                }
            } }
        }
        worst / self.unit
    }

    fn drain(&mut self) {
        while let Some(c) = self.pop() {
            while if self.cfg.lk { self.improve_lk(c) } else { self.improve(c) } {}
        }
    }
    fn kick(&mut self, rng: &mut Rng, spot: &mut usize) -> bool {
        let n = self.n;
        *spot = if self.cfg.sweep { (*spot + rng.below(100)) % n } else { rng.below(n) };
        if self.cfg.aim > 1 && rng.below(2) == 0 { // the worst placed of a few random cities (ticket 13)
            let bad = |c: usize, s: &Self| s.d.d(c as u32, s.next(c as u32)) - s.cand[c * s.k].0;
            for _ in 1..self.cfg.aim { let x = rng.below(n); if bad(x, self) > bad(*spot, self) { *spot = x; } }
        }
        if D::DUMMY && self.cfg.zkick > 0.0 && rng.unit() < self.cfg.zkick { *spot = n - 1; }
        self.kick_at(rng, *spot as u32)
    }
    fn kick_at(&mut self, rng: &mut Rng, c: u32) -> bool {
        let n = self.n;
        let steps = if self.cfg.vary { 2 + rng.below(2 * self.cfg.steps) } else { self.cfg.steps };
        let cuts = if self.cfg.kick == "seg3" { 3 } else { 4 };
        let mut l = [0u32; KM];
        if self.cfg.kick == "walk" || (self.cfg.kick == "mix" && rng.below(2) == 0) {
            for j in 0..4 {
                let mut v = c;
                if j > 0 { for _ in 0..steps { let row = if D::DIRECTED { v as usize + self.n * rng.below(2) } else { v as usize }; let e = self.cand[row * self.k + rng.below(self.k)]; if e.0.is_finite() && (!D::DUMMY || self.cfg.zwalk || e.1 as usize != n - 1) { v = e.1; } } }
                l[j] = self.p(v);
                // on a converted instance one of the two tour edges at a city is always locked: cut the other
                if D::LOCKS && self.d.locked(v, self.next(v)) { l[j] = self.p(self.prev(v)); }
            }
        } else {
            let w = self.cfg.window.min(n);
            let p = self.p(c) as usize;
            for j in 0..cuts { l[j] = ((p + if j == 0 { 0 } else { rng.below(w) }) % n) as u32; }
        }
        l[..cuts].sort_unstable();
        let mut ends = [0u32; 2 * KM];
        for j in 0..cuts {
            if j > 0 && l[j] == l[j - 1] { return false; }
            let a = self.tour.at(l[j] as usize);
            let b = self.next(a);
            (ends[2 * j], ends[2 * j + 1]) = (a, b);
            if D::LOCKS && self.d.locked(a, b) { return false; }
        }
        // three cuts: swap two neighbouring segments; four cuts: the double bridge A D C B
        let mut adj = [0u8; 2 * KM];
        if cuts == 3 { adj[..6].copy_from_slice(&[3, 4, 5, 0, 1, 2]) } else { adj[..8].copy_from_slice(&[5, 4, 7, 6, 1, 0, 3, 2]) }
        let (mut delta, mut cut) = (0.0, 0.0);
        for r in 0..cuts {
            let old = self.d.d(ends[2 * r], ends[2 * r + 1]);
            cut += old;
            delta += self.d.d(ends[2 * r], ends[adj[2 * r] as usize]) - old;
        }
        for &c in &ends[..2 * cuts] { self.push(c); }
        let skew = if D::SKEW { self.acc(self.n).abs() } else { 0.0 };
        self.write(cuts, &ends, &l, &adj);
        self.cost += delta;
        if D::SKEW { self.cost += skew - self.acc(self.n).abs(); }
        if self.cfg.local { self.scale = cut / cuts as f64; }
        if self.cfg.check { self.verify(); }
        true
    }

    /// Keep all changes since the last call.
    fn settle(&mut self) {
        self.tour.forget();
        if !self.listed.is_empty() { while let Some(c) = self.touched.pop() { self.list(c); } }
    }
    /// Take them all back.
    fn revert(&mut self) {
        while self.tour.mark() > 0 { self.undo(); }
        self.touched.clear();
    }
    /// Is the tour edge from a to b much dearer than the cheapest candidates of both cities?
    #[inline(always)] fn is_long(&self, a: u32, b: u32) -> bool {
        (if self.cfg.rawlong { self.d.raw(a, b) - self.near[a as usize].max(self.near[b as usize]) } else { self.d.d(a, b) - self.cand[a as usize * self.k].0.max(self.cand[(b as usize + if D::DIRECTED { self.n } else { 0 }) * self.k].0) }) > self.cfg.long * self.unit && !(D::LOCKS && self.d.locked(a, b)) && !(D::DUMMY && !self.cfg.zhop && a.max(b) as usize == self.n - 1)
    }
    fn list(&mut self, c: u32) {
        if !self.listed[c as usize] && (self.is_long(c, self.next(c)) || self.is_long(self.prev(c), c)) { self.listed[c as usize] = true; self.long.push(c); }
    }

    /// Route kick (ticket 15): reconnect 2 to 4 long tour edges that lie close together, improve, then keep or undo it all.
    /// Extra local kicks before the decision (`repair`) did not help.
    fn hop(&mut self, rng: &mut Rng, temp: f64) {
        // `long` holds every city with a long tour edge, and some that no longer have one. (ticket 09; before, all cities were rescanned)
        if self.listed.is_empty() {
            self.listed = vec![false; self.n];
            for c in 0..self.n as u32 { self.list(c); }
            self.touched.clear();
        }
        if self.long.len() > self.long_max {
            let mut l = std::mem::take(&mut self.long);
            l.retain(|&c| { let keep = self.is_long(c, self.next(c)) || self.is_long(self.prev(c), c); self.listed[c as usize] = keep; keep });
            self.long = l;
            self.long_max = self.long.len() * 3 / 2 + 50;
        }
        let mut long: Vec<(f64, u32)> = self.long.iter().filter(|&&a| self.is_long(a, self.next(a))).map(|&a| (0.0, a)).collect();
        self.st.long_edges = long.len();
        if long.len() < 3 { return; } // none, as on uniform cities
        let first = long.swap_remove(rng.below(long.len())).1;
        let ends = [first, self.next(first)];
        for e in &mut long { let o = [e.1, self.next(e.1)]; e.0 = ends.iter().flat_map(|&x| o.iter().map(move |&y| (x, y))).map(|(x, y)| if x == y { f64::NEG_INFINITY } else if self.cfg.rawlong { self.d.raw(x, y) } else { self.d.d(x, y) }).fold(f64::INFINITY, f64::min); }
        long.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        long.truncate(self.cfg.hop_near);
        let k = (2 + rng.below(3)).min(long.len() + 1);
        let mut l = [0u32; KM];
        l[0] = self.p(first);
        for x in &mut l[1..k] { *x = self.p(long.swap_remove(rng.below(long.len())).1); }
        l[..k].sort_unstable();
        let mut cities = [0u32; 2 * KM];
        for r in 0..k { cities[2 * r] = self.tour.at(l[r] as usize); cities[2 * r + 1] = self.next(cities[2 * r]); }
        let old: f64 = (0..k).map(|r| self.d.d(cities[2 * r], cities[2 * r + 1])).sum();
        let mut best = (f64::INFINITY, [0u8; 2 * KM]);
        for _ in 0..self.cfg.hop_tries {
            let mut o = [0usize, 1, 2];
            for i in (1..k - 1).rev() { o.swap(i, rng.below(i + 1)); }
            let (mut adj, mut e, mut sum) = ([0u8; 2 * KM], 0, 0.0);
            for j in 0..k { // segment i runs from end 2i+1 to end 2i+2; the last one stays in place
                let (mut a, mut b) = if j < k - 1 { (2 * o[j] + 1, 2 * o[j] + 2) } else { (2 * k - 1, 0) };
                if !D::DIRECTED && j < k - 1 && rng.below(2) == 0 { std::mem::swap(&mut a, &mut b); }
                adj[e] = a as u8; adj[a] = e as u8;
                sum += self.d.d(cities[e], cities[a]);
                e = b;
            }
            if sum < best.0 && (0..k).any(|r| adj[2 * r] as usize != 2 * r + 1) { best = (sum, adj); }
        }
        if best.0.is_infinite() { return; }
        let before = self.cost;
        for &c in &cities[..2 * k] { self.push(c); }
        let skew = if D::SKEW { self.acc(self.n).abs() } else { 0.0 };
        self.write(k, &cities, &l, &best.1);
        self.cost += best.0 - old;
        if D::SKEW { self.cost += skew - self.acc(self.n).abs(); }
        self.drain();
        for _ in 0..self.cfg.repair {
            let (mark, c0) = (self.tour.mark(), self.cost);
            let c = cities[rng.below(2 * k)];
            if !self.kick_at(rng, c) { continue; }
            self.st.kicks += 1;
            self.drain();
            if self.cost > c0 { while self.tour.mark() > mark { self.undo(); } self.cost = c0; }
        }
        self.st.hops += 1;
        let worse = self.cost - before;
        if worse <= 0.0 || (temp > 0.0 && worse < -temp * self.scale * rng.unit().ln()) {
            self.st.hops_better += (worse < -self.eps) as u64;
            self.st.hops_worse += (worse > self.eps) as u64;
            self.settle();
        } else {
            self.revert();
            self.cost = before;
        }
        if self.cfg.check { self.verify(); }
    }

    pub fn run(&mut self, begin: Instant, budget: f64, rng: &mut Rng) {
        if self.n < 5 { return; } // brute force territory
        if self.cfg.descend { for c in self.tour.order() { self.push(c); } }
        // The first descent of a huge instance must respect the budget too.
        let mut i = 0u32;
        while let Some(c) = self.pop() {
            while if self.cfg.lk { self.improve_lk(c) } else { self.improve(c) } {}
            self.settle();
            i += 1;
            if i & 255 == 0 && begin.elapsed().as_secs_f64() > budget { return; }
        }
        self.st.descent_s = begin.elapsed().as_secs_f64();
        self.st.descent_cost = self.cost;
        if self.n < 8 { return; }
        let (mut spot, mut temp, mut hop_temp) = (0, 0.0, 0.0);
        let (t0, t1) = self.cfg.cool.unwrap_or((self.st.descent_s, budget));
        let (mut tries, mut hop_s) = (0u64, 0.0);
        loop {
            if tries & 31 == 0 {
                let t = begin.elapsed().as_secs_f64();
                if t >= budget || self.st.kicks >= self.cfg.maxkicks || (self.cfg.fixed && tries / 20 > self.cfg.maxkicks) { break; }
                let left = (1.0 - if self.cfg.fixed { self.st.kicks as f64 / self.cfg.maxkicks as f64 } else { (t - t0) / (t1 - t0) }).max(0.0);
                (temp, hop_temp) = (self.cfg.temp * left, self.cfg.hop_temp.unwrap_or(self.cfg.temp) * left);
            }
            tries += 1;
            if self.cfg.hop > 0.0 {
                let t = begin.elapsed().as_secs_f64();
                if self.cfg.fixed || hop_s <= self.cfg.hop * (t - self.st.descent_s) { self.hop(rng, hop_temp); hop_s += begin.elapsed().as_secs_f64() - t; } // a local kick always follows
            }
            let before = self.cost;
            if !self.kick(rng, &mut spot) { continue; }
            self.st.kicks += 1;
            self.drain();
            let worse = self.cost - before;
            if worse <= 0.0 || (temp > 0.0 && worse < -temp * self.scale * rng.unit().ln()) {
                self.st.accepted += (worse < 0.0) as u64;
                self.settle();
            } else {
                self.revert();
                self.cost = before;
                if self.cfg.check { self.verify(); }
            }
        }
    }
}
