//! PROTOTYPE, throwaway: which core search should the spec commit to? (ticket 07)
//! proto FILE --budget S --seed N --out TOUR [--breadth 5,5,3 (depth 4) --cand 10 --quad 0 ...]
mod geo;
mod search;
mod tour;
use search::*;
use tour::{Array, List, Tour};
use std::{collections::HashMap, time::Instant};

pub trait Cost {
    const LOCKS: bool = false;
    fn n(&self) -> usize;
    fn d(&self, a: u32, b: u32) -> f64;
    fn locked(&self, _a: u32, _b: u32) -> bool { false }
    fn locks(&self) -> Vec<(u32, u32)> { vec![] }
    /// How much larger every tour is than with the original costs.
    fn shift(&self) -> f64 { 0.0 }
    /// The same costs for cities lo..hi only, renumbered from 0. (ticket 13)
    fn part(&self, _lo: usize, _hi: usize) -> Self where Self: Sized { unimplemented!() }
}
/// R: 0 plain, 1 rounded to nearest, 2 rounded up.
struct Plane<P, const R: u8>(Vec<[P; 2]>);
impl<P: Copy + Into<f64>, const R: u8> Cost for Plane<P, R> {
    fn n(&self) -> usize { self.0.len() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 {
        let (p, q) = unsafe { (self.0.get_unchecked(a as usize), self.0.get_unchecked(b as usize)) };
        let (x, y): (f64, f64) = (p[0].into() - q[0].into(), p[1].into() - q[1].into());
        let d = (x * x + y * y).sqrt();
        // `floor` and `ceil` are library calls on baseline x86-64; the cast is one instruction.
        match R { 0 => d, 1 => (d + 0.5) as i64 as f64, _ => { let t = d as i64 as f64; if t < d { t + 1.0 } else { t } } }
    }
    fn part(&self, lo: usize, hi: usize) -> Self { Plane(self.0[lo..hi].to_vec()) }
}
/// Costs shifted by a price per city. Every tour changes by the same amount.
pub struct Priced<D> { pub d: D, pub pi: Vec<f64> }
impl<D: Cost> Cost for Priced<D> {
    fn n(&self) -> usize { self.d.n() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { unsafe { self.d.d(a, b) + self.pi.get_unchecked(a as usize) + self.pi.get_unchecked(b as usize) } }
    fn shift(&self) -> f64 { 2.0 * self.pi.iter().sum::<f64>() }
    fn part(&self, lo: usize, hi: usize) -> Self { Priced { d: self.d.part(lo, hi), pi: self.pi[lo..hi].to_vec() } }
}
/// One region of a larger instance: a locked edge stands for the piece of tour outside between its two ends.
struct Region<D> { d: D, lock: Vec<[u32; 2]> }
impl<D: Cost> Cost for Region<D> {
    const LOCKS: bool = true;
    fn n(&self) -> usize { self.d.n() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { self.d.d(a, b) }
    #[inline(always)] fn locked(&self, a: u32, b: u32) -> bool { let l = unsafe { self.lock.get_unchecked(a as usize) }; l[0] == b || l[1] == b }
    fn locks(&self) -> Vec<(u32, u32)> { (0..self.lock.len() as u32).flat_map(|a| self.lock[a as usize].into_iter().filter(move |&b| b != u32::MAX && a < b).map(move |b| (a, b))).collect() }
}
struct Matrix<T> { n: usize, m: Vec<T> }
impl<T: Copy + Into<f64>> Cost for Matrix<T> {
    fn n(&self) -> usize { self.n }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { unsafe { (*self.m.get_unchecked(a as usize * self.n + b as usize)).into() } }
}
/// Converted instance: arrival copies 0..n, departure copies n..2n, read through the original matrix.
struct Converted { n: usize, m: Vec<f64>, big: f64 }
impl Cost for Converted {
    const LOCKS: bool = true;
    fn n(&self) -> usize { 2 * self.n }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 {
        let (a, b) = if a < b { (a as usize, b as usize) } else { (b as usize, a as usize) };
        if a >= self.n || b < self.n { self.big } else if b == a + self.n { 0.0 } else { unsafe { *self.m.get_unchecked((b - self.n) * self.n + a) } }
    }
    #[inline(always)] fn locked(&self, a: u32, b: u32) -> bool { a.abs_diff(b) as usize == self.n }
    fn locks(&self) -> Vec<(u32, u32)> { (0..self.n as u32).map(|i| (i, i + self.n as u32)).collect() }
}
pub fn length<D: Cost>(d: &D, t: &[u32]) -> f64 { (0..t.len()).map(|i| d.d(t[i], t[(i + 1) % t.len()])).sum() }

pub struct Rng(u64);
impl Rng {
    pub fn next(&mut self) -> u64 { self.0 ^= self.0 >> 12; self.0 ^= self.0 << 25; self.0 ^= self.0 >> 27; self.0.wrapping_mul(0x2545F4914F6CDD1D) }
    pub fn below(&mut self, n: usize) -> usize { (((self.next() >> 32) * n as u64) >> 32) as usize }
    pub fn unit(&mut self) -> f64 { ((self.next() >> 11) + 1) as f64 / (1u64 << 53) as f64 }
}

/// Tours read from files, in internal numbering: `--from` starts there, `--extra` forces its edges into the candidate set. (ticket 15)
static FROM: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
static EXTRA: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();

static CAND_OUT: std::sync::OnceLock<(String, Vec<u32>)> = std::sync::OnceLock::new();
struct Args(HashMap<String, String>);
impl Args { fn get<T: std::str::FromStr>(&self, k: &str, d: T) -> T { self.0.get(k).map(|v| v.parse().ok().unwrap_or_else(|| panic!("bad --{k}"))).unwrap_or(d) } }

fn cfg(a: &Args) -> Cfg {
    let b: Vec<usize> = a.get("breadth", "5,5".to_string()).split(',').map(|x| x.parse().unwrap()).collect();
    let depth = a.get("depth", b.len() + 1);
    assert!(depth <= KM && depth >= 2 && b.len() >= depth - 1);
    Cfg { depth, tail: a.get("tail", 0), breadth: b, best: a.get("best", 0) == 1, lk: a.get("lk", 0) == 1, kick: a.get("kick", "seg4".into()), window: a.get("window", 50), steps: a.get("steps", 8),
        sweep: a.get("sweep", 0) == 1, temp: a.get("temp", 0.0), local: a.get("local", 0) == 1, check: a.get("check", 0) == 1, prof: a.get("prof", 0) == 1, maxkicks: a.get("maxkicks", u64::MAX), cool: None, descend: true, aim: a.get("aim", 1), vary: a.get("vary", 0) == 1, hop: a.get("hop", 0.0), repair: a.get("repair", 100), hop_near: a.get("hopnear", 8), hop_tries: a.get("hoptries", 4), long: a.get("long", 5.0), short: a.get("short", 1000), fixed: a.get("fixed", 0) == 1, far: a.get("far", 0.0), far_breadth: a.get("farb", "8,8,8,4".to_string()).split(',').map(|x| x.parse().unwrap()).collect() }
}

fn solve<D: Cost>(d: &D, pts: Option<&[[f64; 2]]>, mut cand: Vec<(f64, u32)>, k: usize, a: &Args, begin: Instant) -> Vec<u32> {
    if let Some(t) = EXTRA.get() { // the dearest other candidates make room
        let n = d.n();
        let mut near = vec![vec![]; n];
        for i in 0..n { let (x, y) = (t[i], t[(i + 1) % n]); near[x as usize].push(y); near[y as usize].push(x); }
        let mut new = Vec::with_capacity(n * k);
        let mut added = 0;
        for c in 0..n {
            let row = &cand[c * k..][..k];
            added += near[c].iter().filter(|x| !row.iter().any(|e| e.1 == **x)).count();
            let mut s = near[c].clone();
            for e in row { if s.len() < k && e.0.is_finite() && !s.contains(&e.1) { s.push(e.1); } }
            geo::push_row(d, c as u32, &s, k, &mut new);
        }
        eprintln!("extra candidates: {added}");
        cand = new;
    }
    if let Some((f, ord)) = CAND_OUT.get() {
        std::fs::write(f, (0..d.n()).map(|c| (c, &cand[c * k..][..k])).map(|(c, r)| std::iter::once(ord[c]).chain(r.iter().filter(|e| e.0.is_finite()).map(|e| ord[e.1 as usize])).map(|x| x.to_string()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")).unwrap();
    }
    let mut rng = Rng(a.get("seed", 1u64).wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let mut c = cfg(a);
    for b in &mut c.breadth { *b = (*b).min(k); }
    let t_cand = begin.elapsed().as_secs_f64();
    let start: String = a.get("start", "greedy".into());
    let tour = match start.as_str() {
        _ if FROM.get().is_some() => FROM.get().unwrap().clone(),
        "greedy" => geo::greedy(d, pts, &cand, k),
        "nearest" => geo::nearest_city(pts.unwrap(), &mut rng),
        "insertion" => geo::insertion(d, false, &mut rng),
        "regret" => geo::insertion(d, true, &mut rng),
        "curve" => (0..d.n() as u32).collect(), // cities are already in curve order
        _ => panic!("unknown start"),
    };
    let t_start = begin.elapsed().as_secs_f64();
    // `--fair 1`: the search gets the whole budget, whatever the start took to build.
    let budget = a.get("budget", 1.0) + if a.get("fair", 0) == 1 { t_start } else { 0.0 };
    let runs = a.get("runs", 1usize);
    if runs > 1 { return merged(d, tour, &cand, k, c, a, budget, runs, begin, &mut rng); }
    let region = a.get("region", 0usize);
    if region > 0 && d.n() > region * 3 / 2 { return regions(d, tour, &cand, k, c, a, budget, region, begin, &mut rng); }
    if a.get("list", 0) == 1 { single::<D, List>(d, tour, &cand, k, c, a, budget, begin, t_cand, t_start, &mut rng) }
    else { single::<D, Array>(d, tour, &cand, k, c, a, budget, begin, t_cand, t_start, &mut rng) }
}
fn single<D: Cost, T: Tour>(d: &D, tour: Vec<u32>, cand: &[(f64, u32)], k: usize, c: Cfg, a: &Args, budget: f64, begin: Instant, t_cand: f64, t_start: f64, rng: &mut Rng) -> Vec<u32> {
    let mut s = Search::<D, T>::new(d, tour, cand, k, c);
    s.scale = a.get("scale", s.scale);
    let c0 = s.cost;
    s.run(begin, budget, rng);
    s.st.search_s = begin.elapsed().as_secs_f64() - s.st.descent_s;
    s.verify();
    eprintln!("n={} cost={} start_cost={} t_cand={:.3} t_start={:.3} wall={:.3} {:?}", d.n(), s.cost - d.shift(), c0 - d.shift(), t_cand, t_start, begin.elapsed().as_secs_f64(), s.st);
    s.tour.order()
}

/// Cities are numbered along the Hilbert curve, so a range of numbers is a compact region. Each region is
/// searched on its own small array; several rounds with shifted borders. (ticket 13)
fn regions<D: Cost>(d: &D, tour: Vec<u32>, cand: &[(f64, u32)], k: usize, c: Cfg, a: &Args, budget: f64, size: usize, begin: Instant, rng: &mut Rng) -> Vec<u32> {
    let n = d.n();
    let mut s = Search::<D, Array>::new(d, tour, cand, k, Cfg { maxkicks: 0, ..c.clone() });
    s.scale = a.get("scale", s.scale);
    s.run(begin, budget, rng);
    let (t0, rounds) = (s.st.descent_s, a.get("rounds", 5usize));
    let (eps, scale, mut cost, mut tour, mut kicks) = (s.eps, s.scale, s.cost, s.tour.order(), 0);
    let now = || begin.elapsed().as_secs_f64();
    if t0 == 0.0 { eprintln!("n={n} cost={} wall={:.3} descent_s: 0 kicks: 0 (descent cut short)", cost - d.shift(), now()); return tour; }
    let parts = n.div_ceil(size);
    let mut pos = vec![0u32; n];
    for r in 0..rounds {
        let shift = if r == 0 { 0 } else { rng.below(n / parts) };
        let mut cuts: Vec<usize> = (0..=parts).map(|i| i * n / parts).collect();
        if shift > 0 { for x in &mut cuts[1..parts] { *x = *x - n / parts + shift; } cuts.insert(parts, n - n / parts + shift); }
        cuts.dedup();
        for w in 0..cuts.len() - 1 {
            let (lo, hi) = (cuts[w], cuts[w + 1]);
            if hi - lo < 8 { continue; }
            let end = t0 + (budget - t0) * (r as f64 + hi as f64 / n as f64) / rounds as f64;
            let t = now();
            let len = (end - t).max(1e-6);
            let inside = |x: u32| (x as usize) >= lo && (x as usize) < hi;
            for (i, &x) in tour.iter().enumerate() { pos[x as usize] = i as u32; }
            let sub: Vec<u32> = tour.iter().filter(|&&x| inside(x)).map(|&x| x - lo as u32).collect();
            let m = sub.len();
            let mut lock = vec![[u32::MAX; 2]; m];
            for i in 0..m {
                let (x, y) = (sub[i], sub[(i + 1) % m]);
                if (pos[x as usize + lo] as usize + 1) % n != pos[y as usize + lo] as usize { lock[x as usize][1] = y; lock[y as usize][0] = x; }
            }
            let mut cs = Vec::with_capacity(m * k);
            for x in lo..hi {
                cs.extend(cand[x * k..][..k].iter().filter(|e| e.0.is_finite() && inside(e.1)).map(|e| (e.0, e.1 - lo as u32)));
                cs.resize((x - lo + 1) * k, (f64::INFINITY, (x - lo) as u32));
            }
            let rd = Region { d: d.part(lo, hi), lock };
            let mut q = Search::<_, Array>::new(&rd, sub, &cs, k, Cfg { cool: Some((t - r as f64 * len, t + (rounds - r) as f64 * len)), descend: false, ..c.clone() });
            (q.eps, q.scale) = (eps, scale);
            let before = q.cost;
            q.run(begin, end, rng);
            cost += q.cost - before;
            kicks += q.st.kicks;
            // Put the outside pieces back between the ends of their locked edges.
            let mut full = Vec::with_capacity(n);
            let sub = q.tour.order();
            for i in 0..m {
                let (x, y) = (sub[i], sub[(i + 1) % m]);
                full.push(x + lo as u32);
                let [p, nx] = rd.lock[x as usize];
                let dir = if nx == y { 1 } else if p == y { n - 1 } else { continue };
                let mut j = (pos[x as usize + lo] as usize + dir) % n;
                while tour[j] != y + lo as u32 { full.push(tour[j]); j = (j + dir) % n; }
            }
            assert_eq!(full.len(), n);
            tour = full;
        }
    }
    let real = length(d, &tour);
    assert!((real - cost).abs() <= 1e-9 * real.abs().max(1.0), "cost {cost} but tour is {real}");
    eprintln!("n={n} cost={} wall={:.3} descent_s: {t0} kicks: {kicks}", cost - d.shift(), now());
    tour
}

/// Partition crossover: where tour `b` differs from `a`, the differences fall into groups that share no city.
/// Each group that is cheaper in `b` and keeps `a` one closed tour is copied into `a`. Returns (gain, copied, refused).
fn cross<D: Cost>(d: &D, a: &mut Vec<u32>, b: &[u32]) -> (f64, usize, usize) {
    let n = a.len();
    let around = |t: &[u32]| { let mut v = vec![[0u32; 2]; n]; for i in 0..n { v[t[i] as usize] = [t[(i + n - 1) % n], t[(i + 1) % n]]; } v };
    let (na, nb) = (around(a), around(b));
    let only = |t: &[u32], other: &[[u32; 2]]| -> Vec<(u32, u32)> { (0..n).map(|i| (t[i], t[(i + 1) % n])).filter(|e| !other[e.0 as usize].contains(&e.1)).collect() };
    let (ea, eb) = (only(a, &nb), only(b, &na));
    let mut uf: Vec<u32> = (0..n as u32).collect();
    for &(x, y) in ea.iter().chain(&eb) { let (x, y) = (geo::find(&mut uf, x), geo::find(&mut uf, y)); uf[x as usize] = y; }
    let mut groups: HashMap<u32, [Vec<(u32, u32)>; 2]> = HashMap::new();
    for (w, es) in [&ea, &eb].into_iter().enumerate() { for &e in es { groups.entry(geo::find(&mut uf, e.0)).or_default()[w].push(e); } }
    let mut groups: Vec<(f64, [Vec<(u32, u32)>; 2])> = groups.into_values().map(|g| {
        let w = |es: &[(u32, u32)]| es.iter().map(|e| d.d(e.0, e.1)).sum::<f64>();
        (w(&g[0]) - w(&g[1]), g)
    }).filter(|g| g.0 > 1e-6).collect();
    groups.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1[0].cmp(&y.1[0])));
    let mut pos = vec![0u32; n];
    for (i, &c) in a.iter().enumerate() { pos[c as usize] = i as u32; }
    let (mut gain, mut done) = (0.0, 0);
    loop { // copying one group can make another one possible
        let before = done;
        groups.retain(|(g, [out, new])| {
            let k = out.len();
            // left position of every removed edge, in tour order; edge r has ends 2r (left) and 2r+1 (right)
            let mut l: Vec<usize> = out.iter().map(|&(x, y)| { let (p, q) = (pos[x as usize] as usize, pos[y as usize] as usize); if (p + 1) % n == q { p } else { q } }).collect();
            l.sort_unstable();
            let mut ends: HashMap<u32, Vec<usize>> = HashMap::new();
            for (r, &p) in l.iter().enumerate() { ends.entry(a[p]).or_default().push(2 * r); ends.entry(a[(p + 1) % n]).or_default().push(2 * r + 1); }
            let mut adj = vec![0; 2 * k];
            for (x, y) in new { let (e, f) = (ends.get_mut(x).unwrap().pop().unwrap(), ends.get_mut(y).unwrap().pop().unwrap()); adj[e] = f; adj[f] = e; }
            let (mut e, mut order) = (1, vec![]);
            loop {
                order.push(e);
                e = adj[if e & 1 == 1 { (e + 1) % (2 * k) } else { (e + 2 * k - 1) % (2 * k) }];
                if e == 1 || order.len() > k { break; }
            }
            if order.len() != k { return true; }
            let mut t = Vec::with_capacity(n);
            for e in order {
                if e & 1 == 1 { let (mut i, to) = ((l[e / 2] + 1) % n, l[(e / 2 + 1) % k]); loop { t.push(a[i]); if i == to { break; } i = (i + 1) % n; } }
                else { let (mut i, to) = (l[e / 2], (l[(e / 2 + k - 1) % k] + 1) % n); loop { t.push(a[i]); if i == to { break; } i = (i + n - 1) % n; } }
            }
            assert_eq!(t.len(), n);
            *a = t;
            for (i, &c) in a.iter().enumerate() { pos[c as usize] = i as u32; }
            gain += g;
            done += 1;
            false
        });
        if done == before { break; }
    }
    (gain, done, groups.len())
}

/// Several short runs, then one search from the best tour that may only add edges found in any of them. (ticket 13)
fn merged<D: Cost>(d: &D, tour: Vec<u32>, cand: &[(f64, u32)], k: usize, c: Cfg, a: &Args, budget: f64, runs: usize, begin: Instant, rng: &mut Rng) -> Vec<u32> {
    let n = d.n();
    let share = a.get("share", 0.8); // of the time for the separate runs; the rest continues from the merged tour
    let mut tours: Vec<(f64, Vec<u32>)> = vec![];
    let (mut kicks, t0) = (0, begin.elapsed().as_secs_f64());
    for r in 0..runs {
        let mut s = Search::<D, Array>::new(d, tour.clone(), cand, k, c.clone());
        s.scale = a.get("scale", s.scale);
        s.run(begin, t0 + (budget - t0) * share * (r + 1) as f64 / runs as f64, rng);
        kicks += s.st.kicks;
        tours.push((s.cost, s.tour.order()));
    }
    tours.sort_by(|a, b| a.0.total_cmp(&b.0));
    if a.get("union", 0) == 0 {
        let (c0, mut t) = (tours[0].0, tours[0].1.clone());
        let mut stats = vec![];
        for (_, b) in &tours[1..] { stats.push(cross(d, &mut t, b)); }
        let (m, tm) = (length(d, &t), begin.elapsed().as_secs_f64());
        assert!((c0 - stats.iter().map(|s| s.0).sum::<f64>() - m).abs() < 1e-6 * m.abs());
        let mut f = Search::<D, Array>::new(d, t, cand, k, Cfg { temp: c.temp * a.get("retemp", 0.2), ..c });
        f.run(begin, budget, rng);
        eprintln!("n={n} cost={} wall={:.3} descent_s: 0 kicks: {} runs {:?} merge {m} at {tm:.2} {stats:?}", f.cost - d.shift(), begin.elapsed().as_secs_f64(), kicks + f.st.kicks, tours.iter().map(|t| t.0 - d.shift()).collect::<Vec<_>>(), m = m - d.shift());
        return f.tour.order();
    }
    let ku = 8;
    let mut sets = vec![Vec::<u32>::new(); n];
    for (_, t) in &tours { for i in 0..n { let (x, y) = (t[i], t[(i + 1) % n]); for (x, y) in [(x, y), (y, x)] { let s = &mut sets[x as usize]; if s.len() < ku && !s.contains(&y) { s.push(y); } } } }
    let mut u = Vec::with_capacity(n * ku);
    for x in 0..n { geo::push_row(d, x as u32, &sets[x], ku, &mut u); }
    let edges = u.iter().filter(|e| e.0.is_finite()).count() / 2;
    let depth = a.get("mdepth", 8usize);
    let mut s = Search::<D, Array>::new(d, tours[0].1.clone(), &u, ku, Cfg { depth, breadth: vec![ku; depth], maxkicks: 0, ..c.clone() });
    s.run(begin, budget, rng);
    let (m, tm) = (s.cost, begin.elapsed().as_secs_f64());
    let mut f = Search::<D, Array>::new(d, s.tour.order(), cand, k, Cfg { temp: c.temp * a.get("retemp", 0.2), ..c });
    f.run(begin, budget, rng);
    kicks += f.st.kicks;
    eprintln!("n={n} cost={} wall={:.3} descent_s: 0 kicks: {kicks} runs {:?} union_edges {edges} merge {m} at {tm:.2}", f.cost - d.shift(), begin.elapsed().as_secs_f64(), tours.iter().map(|t| t.0).collect::<Vec<_>>());
    f.tour.order()
}

/// Prices from spanning trees on a sparse graph, then candidates by alpha (how much a tree grows if it must use the edge).
fn own_prices<D: Cost>(d: D, pts: &[[f64; 2]], k: usize, q: usize, a: &Args, begin: Instant) -> Vec<u32> {
    let n = pts.len();
    let wide = a.get("wide", 3usize);
    let kw = 4 * wide;
    let sparse = geo::candidates(&d, pts, kw, wide);
    let (d, sets) = geo::prices(d, &sparse, kw, k, a.get("ascent", 50), a.get("share_ascent", 0.2) * a.get("budget", 1.0), a.get("step", 0.1), a.get("decay", 0.01));
    let own = if q > 0 { geo::candidates(&d.d, pts, 4 * q, q) } else { vec![] };
    let mut cand = Vec::with_capacity(n * k);
    for c in 0..n {
        let mut s: Vec<u32> = sets[c].iter().copied().take(a.get("alpha", 5)).collect();
        if q > 0 { for e in &own[c * 4 * q..][..4 * q] { if e.0.is_finite() && !s.contains(&e.1) && s.len() < k { s.push(e.1); } } }
        for &x in &sets[c] { if s.len() < k && !s.contains(&x) { s.push(x); } }
        geo::push_row(&d, c as u32, &s, k, &mut cand);
    }
    if a.get("price", 1) == 1 { solve(&d, Some(pts), cand, k, a, begin) } else {
        let mut plain = Vec::with_capacity(n * k);
        for c in 0..n { let s: Vec<u32> = cand[c * k..][..k].iter().filter(|e| e.0.is_finite()).map(|e| e.1).collect(); geo::push_row(&d.d, c as u32, &s, k, &mut plain); }
        solve(&d.d, Some(pts), plain, k, a, begin)
    }
}

fn matrix_cands<D: Cost>(d: &D, k: usize) -> Vec<(f64, u32)> {
    let n = d.n();
    let mut all = Vec::with_capacity(n * k);
    let mut row: Vec<(f64, u32)> = Vec::with_capacity(k + 1);
    for c in 0..n as u32 {
        row.clear();
        for x in 0..n as u32 {
            let w = d.d(c, x);
            if row.len() == k && w >= row[k - 1].0 || x == c { continue; }
            if D::LOCKS && (d.locked(c, x) || (c as usize) * 2 / n == (x as usize) * 2 / n) { continue; }
            if row.len() == k { row.pop(); }
            let at = row.partition_point(|e| e.0 <= w);
            row.insert(at, (w, x));
        }
        all.extend_from_slice(&row);
        all.resize((c as usize + 1) * k, (f64::INFINITY, c));
    }
    all
}
/// Candidates that point in different directions, without coordinates: a city is skipped if one already
/// chosen is closer to it than `c` is (relative neighbourhood). The rest is filled with the cheapest.
fn spread_cands<D: Cost>(d: &D, k: usize) -> Vec<(f64, u32)> {
    let n = d.n();
    let near = matrix_cands(d, k);
    let mut all = Vec::with_capacity(n * k);
    let (mut left, mut set) = (Vec::<(f64, u32)>::new(), vec![]);
    for c in 0..n as u32 {
        left.clear();
        left.extend((0..n as u32).filter(|&x| x != c).map(|x| (d.d(c, x), x)));
        set.clear();
        while set.len() < k && !left.is_empty() {
            let x = left.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            set.push(x);
            left.retain(|&(w, y)| y != x && d.d(x, y) >= w);
        }
        for e in &near[c as usize * k..][..k] { if set.len() < k && !set.contains(&e.1) && e.1 != c { set.push(e.1); } }
        geo::push_row(d, c, &set, k, &mut all);
    }
    all
}
fn as_matrix<T: Copy + Into<f64>>(d: &impl Cost, f: impl Fn(f64) -> T, k: usize, a: &Args) -> Vec<u32> {
    let n = d.n() as u32;
    let m = Matrix { n: n as usize, m: (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| f(d.d(i, j))).collect() };
    let begin = Instant::now(); // like fast-tsp: the matrix is the input
    let c = if a.get("spread", 0) == 1 { spread_cands(&m, k) } else { matrix_cands(&m, k) };
    solve(&m, None, c, k, a, begin)
}

fn main() {
    let begin = Instant::now();
    let mut it = std::env::args().skip(1);
    let file = it.next().expect("FILE");
    let mut m = HashMap::new();
    while let Some(k) = it.next() { m.insert(k.trim_start_matches("--").to_string(), it.next().expect("value")); }
    let a = Args(m);
    if file == "selftest" { return selftest(&a); }
    let (k, q) = (a.get("cand", 10usize), a.get("quad", 0usize));
    let text = std::fs::read_to_string(&file).unwrap();
    let tour = if file.ends_with(".mat") {
        let mut v = text.split_ascii_whitespace();
        let n: usize = v.next().unwrap().parse().unwrap();
        v.next();
        let m: Vec<f64> = v.take(n * n).map(|x| x.parse().unwrap()).collect();
        let big = m.iter().cloned().fold(0.0, f64::max) * 100.0 + 1.0;
        let d = Converted { n, m, big };
        let c = matrix_cands(&d, k);
        let t = solve(&d, None, c, k, &a, begin);
        // Keep one copy of each city, in travel direction (arrival before departure).
        let i = t.iter().position(|&c| c == 0).unwrap();
        let fwd = t[(i + 1) % (2 * n)] == n as u32;
        let mut r: Vec<u32> = t.into_iter().filter(|&c| (c as usize) < n).collect();
        if !fwd { r.reverse(); }
        r
    } else {
        let mut pts = vec![];
        let (mut on, mut ceil) = (false, false);
        for l in text.lines() {
            if on {
                let mut w = l.split_ascii_whitespace().skip(1);
                let (Some(x), Some(y)) = (w.next(), w.next()) else { break };
                pts.push([x.parse::<f64>().unwrap(), y.parse::<f64>().unwrap()]);
            } else if l.starts_with("EDGE_WEIGHT_TYPE") { ceil = l.contains("CEIL_2D") } else if l.starts_with("NODE_COORD") { on = true }
        }
        let ord = if a.get("reorder", 1) == 1 { geo::hilbert(&pts) } else { (0..pts.len() as u32).collect() };
        let pts: Vec<[f64; 2]> = ord.iter().map(|&i| pts[i as usize]).collect();
        let mode: String = a.get("type", "f64".into());
        let mut inner = vec![0u32; ord.len()];
        for (i, &o) in ord.iter().enumerate() { inner[o as usize] = i as u32; }
        for (key, cell) in [("from", &FROM), ("extra", &EXTRA)] {
            if let Some(f) = a.0.get(key) { cell.set(std::fs::read_to_string(f).unwrap().split_ascii_whitespace().map(|x| inner[x.parse::<usize>().unwrap()]).collect()).unwrap(); }
        }
        if let Some(f) = a.0.get("dumpcand") { // `--dumpcand FILE`: the search's candidate rows, original numbering
            CAND_OUT.set((f.clone(), ord.clone())).unwrap();
        }
        // `--lkh BASE`: candidates (BASE.cand) and, with `--price 1`, prices (BASE.pi) written by LKH, to test their worth.
        if let Some(base) = a.0.get("lkh") {
            let ints = |e: &str| -> Vec<i64> { std::fs::read_to_string(format!("{base}.{e}")).unwrap().split_ascii_whitespace().map_while(|x| x.parse().ok()).collect() };
            let mut new = vec![0u32; ord.len()];
            for (i, &o) in ord.iter().enumerate() { new[o as usize] = i as u32; }
            let n = ord.len();
            let mut pi = vec![0.0; n];
            if a.get("price", 0) == 1 { for p in ints("pi")[1..].chunks_exact(2) { pi[new[p[0] as usize - 1] as usize] = p[1] as f64 / a.get("precision", 100.0); } }
            let (v, mut i, mut sets) = (ints("cand"), 1, vec![vec![]; n]);
            for _ in 0..n {
                let (c, m) = (new[v[i] as usize - 1], v[i + 2] as usize);
                sets[c as usize] = v[i + 3..][..2 * m].chunks_exact(2).map(|e| new[e[0] as usize - 1]).take(a.get("alpha", 5)).collect::<Vec<u32>>();
                i += 3 + 2 * m;
            }
            if q > 0 {
                let own = geo::candidates(&Plane::<f64, 1>(pts.clone()), &pts, 4 * q, q);
                for c in 0..n { for e in &own[c * 4 * q..][..4 * q] { if e.0.is_finite() && !sets[c].contains(&e.1) && sets[c].len() < k { sets[c].push(e.1); } } }
            }
            let d = Priced { d: Plane::<f64, 1>(pts.clone()), pi };
            let mut cand = vec![];
            for c in 0..n { geo::push_row(&d, c as u32, &sets[c], k, &mut cand); }
            let t = if a.get("price", 0) == 1 { solve(&d, Some(&pts), cand, k, &a, begin) } else { solve(&d.d, Some(&pts), cand, k, &a, begin) };
            let t: Vec<u32> = t.into_iter().map(|c| ord[c as usize]).collect();
            if let Some(o) = a.0.get("out") { std::fs::write(o, t.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("\n")).unwrap(); }
            return;
        }
        let t = match (mode.as_str(), ceil) {
            ("f64", false) if a.get("ascent", 0) > 0 => own_prices(Plane::<f64, 1>(pts.clone()), &pts, k, q, &a, begin),
            ("f64", true) if a.get("ascent", 0) > 0 => own_prices(Plane::<f64, 2>(pts.clone()), &pts, k, q, &a, begin),
            ("f64", false) => { let d = Plane::<f64, 1>(pts.clone()); let c = geo::candidates(&d, &pts, k, q); solve(&d, Some(&pts), c, k, &a, begin) }
            ("f64", true) => { let d = Plane::<f64, 2>(pts.clone()); let c = geo::candidates(&d, &pts, k, q); solve(&d, Some(&pts), c, k, &a, begin) }
            ("plain", _) => { let d = Plane::<f64, 0>(pts.clone()); let c = geo::candidates(&d, &pts, k, q); solve(&d, Some(&pts), c, k, &a, begin) }
            ("f32", _) => { let d = Plane::<f32, 1>(pts.iter().map(|p| p.map(|x| x as f32)).collect()); let c = geo::candidates(&d, &pts, k, q); solve(&d, Some(&pts), c, k, &a, begin) }
            ("mat64", _) => as_matrix(&Plane::<f64, 1>(pts), |x| x, k, &a),
            ("mat32", _) => as_matrix(&Plane::<f64, 1>(pts), |x| x as f32, k, &a),
            ("mat16", _) => as_matrix(&Plane::<f64, 1>(pts), |x| { assert!(x < 65536.0); x as u16 }, k, &a),
            _ => panic!("unknown type"),
        };
        t.into_iter().map(|c| ord[c as usize]).collect()
    };
    if let Some(o) = a.0.get("out") {
        std::fs::write(o, tour.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("\n")).unwrap();
    }
}

/// Small instances with every move and undo checked against a full rescore.
fn selftest(a: &Args) {
    let mut rng = Rng(7);
    let mut worst = 0.0f64;
    for _ in 0..300 {
        let n = 5 + rng.below(8);
        let pts: Vec<[f64; 2]> = (0..n).map(|_| [rng.unit(), rng.unit()]).collect();
        let d = Plane::<f64, 0>(pts.clone());
        let c = geo::candidates(&d, &pts, n - 1, 0);
        let mut m = a.0.clone();
        for (k, v) in [("depth", "3"), ("breadth", "99,99"), ("check", "1")] { m.insert(k.into(), v.into()); }
        let mut cf = cfg(&Args(m));
        for b in &mut cf.breadth { *b = n - 1; }
        worst = worst.max(Search::<_, Array>::new(&d, (0..n as u32).collect(), &c, n - 1, cf.clone()).missed());
        worst = worst.max(Search::<_, List>::new(&d, (0..n as u32).collect(), &c, n - 1, cf).missed());
    }
    eprintln!("largest missed gain, in mean edges: {worst:e}");
    assert!(worst < 1e-6);
    for round in 0..400 {
        let n = if round < 200 { 3 + round % 12 } else { 20 + rng.below(180) };
        let side = [3, 30, 1000][round % 3]; // side 3: many duplicate cities
        let pts: Vec<[f64; 2]> = (0..n).map(|_| [rng.below(side) as f64, rng.below(side) as f64]).collect();
        for (lk, depth, kick, start) in [(0, 5, "seg4", "greedy"), (0, 3, "walk", "nearest"), (0, 6, "seg3", "regret"), (1, 5, "seg4", "insertion"), (0, 2, "seg4", "curve")] {
            let mut m = a.0.clone();
            for (k, v) in [("lk", lk.to_string()), ("tail", (round % 3 * 3).to_string()), ("depth", depth.to_string()), ("breadth", "5,5,5,3,2,1".into()), ("kick", kick.into()), ("start", start.into()),
                ("window", "30".into()), ("steps", "3".into()), ("check", "1".into()), ("maxkicks", if round < 200 { "300" } else { "60" }.into()), ("budget", "9".into()), ("temp", (round % 2).to_string()), ("best", (round / 2 % 2).to_string())] { m.insert(k.into(), v); }
            let k = 7.min(n - 1);
            let d = Plane::<f64, 0>(pts.clone());
            let c = geo::candidates(&d, &pts, k, 1);
            // Ticket 09: both tour structures must follow exactly the same path. Build with BLOCK=2 or 3 so that blocks get cut.
            m.insert("fixed".into(), "1".into());
            m.insert("hop".into(), (round % 2).to_string());
            m.insert("repair".into(), "0".into());
            m.insert("long".into(), "0.5".into());
            let mut both = |d: &dyn Fn(&Args) -> Vec<u32>| {
                m.insert("list".into(), "0".into());
                let array = d(&Args(m.clone()));
                m.insert("list".into(), "1".into());
                for short in ["0", "9", "1000"] {
                    m.insert("short".into(), short.into());
                    assert_eq!(array, d(&Args(m.clone())), "list and array differ");
                }
            };
            both(&|a| solve(&d, Some(&pts), c.clone(), k, a, Instant::now()));
            if start == "greedy" {
                let w = Converted { n, m: (0..n * n).map(|_| rng.below(side) as f64).collect(), big: 1e6 };
                let c = matrix_cands(&w, k);
                both(&|a| solve(&w, None, c.clone(), k, a, Instant::now()));
            }
        }
    }
    eprintln!("selftest ok");
}
