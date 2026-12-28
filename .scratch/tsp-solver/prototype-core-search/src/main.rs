//! PROTOTYPE, throwaway: which core search should the spec commit to? (ticket 07)
//! proto FILE --budget S --seed N --out TOUR [--breadth 5,5,3 (depth 4) --cand 10 --quad 0 ...]
mod asym;
mod eax;
mod geo;
mod search;
mod tour;
use search::*;
use tour::{Array, List, Tour};
use std::{collections::HashMap, time::Instant};

pub trait Cost: Sync {
    const LOCKS: bool = false;
    /// d(a, b) differs from d(b, a), and no stretch may be reversed. (ticket 14)
    const DIRECTED: bool = false;
    /// The direction a tour is travelled in changes its cost by twice the sum of `skew`. (ticket 14)
    const SKEW: bool = false;
    fn skew(&self, _a: u32, _b: u32) -> f64 { 0.0 }
    /// Unit of the temperature, if not the mean edge of the starting tour.
    fn scale(&self) -> Option<f64> { None }
    /// Largest cost: keeps the tolerance on gains above rounding noise when the tour itself costs almost nothing.
    fn largest(&self) -> f64 { 0.0 }
    /// The cost without city prices. (ticket 21)
    fn raw(&self, a: u32, b: u32) -> f64 { self.d(a, b) }
    /// The last city is a dummy: all its edges cost nothing. (ticket 17)
    const DUMMY: bool = false;
    fn n(&self) -> usize;
    fn d(&self, a: u32, b: u32) -> f64;
    fn locked(&self, _a: u32, _b: u32) -> bool { false }
    fn locks(&self) -> Vec<(u32, u32)> { vec![] }
    /// How much larger every tour is than with the original costs.
    fn shift(&self) -> f64 { 0.0 }
    /// The same costs for cities lo..hi only, renumbered from 0. (ticket 13)
    fn part(&self, _lo: usize, _hi: usize) -> Self where Self: Sized { unimplemented!() }
    fn pick(&self, _ids: &[u32]) -> Self where Self: Sized { unimplemented!() }
}
impl<D: Cost> Cost for &D { // ticket 20: the search borrows the matrix, so nobody has to keep a copy
    const LOCKS: bool = D::LOCKS;
    const DIRECTED: bool = D::DIRECTED;
    const SKEW: bool = D::SKEW;
    const DUMMY: bool = D::DUMMY;
    fn n(&self) -> usize { (**self).n() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { (**self).d(a, b) }
    #[inline(always)] fn raw(&self, a: u32, b: u32) -> f64 { (**self).raw(a, b) }
    #[inline(always)] fn skew(&self, a: u32, b: u32) -> f64 { (**self).skew(a, b) }
    #[inline(always)] fn locked(&self, a: u32, b: u32) -> bool { (**self).locked(a, b) }
    fn locks(&self) -> Vec<(u32, u32)> { (**self).locks() }
    fn scale(&self) -> Option<f64> { (**self).scale() }
    fn largest(&self) -> f64 { (**self).largest() }
    fn shift(&self) -> f64 { (**self).shift() }
}
/// R: 0 plain, 1 rounded to nearest, 2 rounded up.
struct Plane<P, const R: u8>(Vec<[P; 2]>);
impl<P: Copy + Into<f64> + Sync, const R: u8> Cost for Plane<P, R> {
    fn n(&self) -> usize { self.0.len() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 {
        let (p, q) = unsafe { (self.0.get_unchecked(a as usize), self.0.get_unchecked(b as usize)) };
        let (x, y): (f64, f64) = (p[0].into() - q[0].into(), p[1].into() - q[1].into());
        let d = (x * x + y * y).sqrt();
        // `floor` and `ceil` are library calls on baseline x86-64; the cast is one instruction.
        match R { 0 => d, 1 => (d + 0.5) as i64 as f64, _ => { let t = d as i64 as f64; if t < d { t + 1.0 } else { t } } }
    }
    fn part(&self, lo: usize, hi: usize) -> Self { Plane(self.0[lo..hi].to_vec()) }
    fn pick(&self, ids: &[u32]) -> Self { Plane(ids.iter().map(|&i| self.0[i as usize]).collect()) }
}
/// Costs shifted by a price per city. Every tour changes by the same amount.
pub struct Priced<D> { pub d: D, pub pi: Vec<f64> }
impl<D: Cost> Cost for Priced<D> {
    const LOCKS: bool = D::LOCKS;
    const SKEW: bool = D::SKEW;
    const DUMMY: bool = D::DUMMY;
    #[inline(always)] fn skew(&self, a: u32, b: u32) -> f64 { self.d.skew(a, b) }
    fn largest(&self) -> f64 { self.d.largest() }
    #[inline(always)] fn locked(&self, a: u32, b: u32) -> bool { self.d.locked(a, b) }
    fn locks(&self) -> Vec<(u32, u32)> { self.d.locks() }
    fn n(&self) -> usize { self.d.n() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { unsafe { self.d.d(a, b) + self.pi.get_unchecked(a as usize) + self.pi.get_unchecked(b as usize) } }
    #[inline(always)] fn raw(&self, a: u32, b: u32) -> f64 { self.d.raw(a, b) }
    fn shift(&self) -> f64 { self.d.shift() + 2.0 * self.pi.iter().sum::<f64>() }
    fn part(&self, lo: usize, hi: usize) -> Self { Priced { d: self.d.part(lo, hi), pi: self.pi[lo..hi].to_vec() } }
    fn pick(&self, ids: &[u32]) -> Self { Priced { d: self.d.pick(ids), pi: ids.iter().map(|&i| self.pi[i as usize]).collect() } }
}
/// A path as a tour (ticket 17). Z: city z, the last one, is a dummy. L: the cities in `lock` stay neighbours.
/// The locked edge keeps its cost, which `shift` takes out again; so `d` needs no branch for it.
/// Skewed costs: the locked edge is so much cheaper from lock[0] to lock[1] that every tour is counted in that direction.
struct Path<D, const Z: bool, const L: bool> { d: D, z: u32, lock: [u32; 2], big: f64 }
impl<D: Cost, const Z: bool, const L: bool> Cost for Path<D, Z, L> {
    const LOCKS: bool = L;
    const DUMMY: bool = Z;
    const SKEW: bool = D::SKEW;
    fn n(&self) -> usize { self.d.n() + Z as usize }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { if Z && (a == self.z || b == self.z) { 0.0 } else { self.d.d(a, b) } }
    #[inline(always)] fn skew(&self, a: u32, b: u32) -> f64 {
        if L && [a, b] == self.lock { -self.big } else if L && [b, a] == self.lock { self.big } else if Z && (a == self.z || b == self.z) { 0.0 } else { self.d.skew(a, b) }
    }
    #[inline(always)] fn locked(&self, a: u32, b: u32) -> bool { L && ([a, b] == self.lock || [b, a] == self.lock) }
    fn locks(&self) -> Vec<(u32, u32)> { if L { vec![(self.lock[0], self.lock[1])] } else { vec![] } }
    fn shift(&self) -> f64 { if L { self.d(self.lock[0], self.lock[1]) - self.big } else { 0.0 } }
    fn largest(&self) -> f64 { self.d.largest().max(self.big) }
}
/// One region of a larger instance: a locked edge stands for the piece of tour outside between its two ends.
struct Region<D> { d: D, lock: Vec<[u32; 2]> }
impl<D: Cost> Cost for Region<D> {
    fn shift(&self) -> f64 { self.d.shift() } // city prices are no part of an edge's length
    const LOCKS: bool = true;
    #[inline(always)] fn raw(&self, a: u32, b: u32) -> f64 { self.d.raw(a, b) }
    fn n(&self) -> usize { self.d.n() }
    #[inline(always)] fn d(&self, a: u32, b: u32) -> f64 { self.d.d(a, b) }
    #[inline(always)] fn locked(&self, a: u32, b: u32) -> bool { let l = unsafe { self.lock.get_unchecked(a as usize) }; l[0] == b || l[1] == b }
    fn locks(&self) -> Vec<(u32, u32)> { (0..self.lock.len() as u32).flat_map(|a| self.lock[a as usize].into_iter().filter(move |&b| b != u32::MAX && a < b).map(move |b| (a, b))).collect() }
}
struct Matrix<T> { n: usize, m: Vec<T> }
impl<T: Copy + Into<f64> + Sync> Cost for Matrix<T> {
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
pub fn length<D: Cost>(d: &D, t: &[u32]) -> f64 {
    let sum = |f: &dyn Fn(u32, u32) -> f64| (0..t.len()).map(|i| f(t[i], t[(i + 1) % t.len()])).sum::<f64>();
    sum(&|a, b| d.d(a, b)) - if D::SKEW { sum(&|a, b| d.skew(a, b)).abs() } else { 0.0 }
}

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

fn cfg(a: &Args, n: usize) -> Cfg {
    let b: Vec<usize> = a.get("breadth", "5,5".to_string()).split(',').map(|x| x.parse().unwrap()).collect();
    let depth = a.get("depth", b.len() + 1);
    assert!(depth <= KM && depth >= 2 && b.len() >= depth - 1);
    let fixed = a.get("fixed", 0) == 1;
    // `--hoptemp 4`: what the library does. Route kicks start at this many mean edges per millisecond per city, at most at this many.
    let ms = if fixed { a.get("maxkicks", u64::MAX) as f64 / 20.0 } else { 1000.0 * a.get("budget", 1.0) };
    let hop_temp = a.0.contains_key("hoptemp").then(|| (a.get("hoptemp", 0.0) * (ms / n as f64).min(1.0)).max(a.get("temp", 0.0)));
    Cfg { depth, tail: a.get("tail", 0), breadth: b, best: a.get("best", 0) == 1, lk: a.get("lk", 0) == 1, kick: a.get("kick", "seg4".into()), window: a.get("window", 50), steps: a.get("steps", 8),
        sweep: a.get("sweep", 0) == 1, temp: a.get("temp", 0.0), hop_temp, local: a.get("local", 0) == 1, check: a.get("check", 0) == 1, prof: a.get("prof", 0) == 1, maxkicks: a.get("maxkicks", u64::MAX), cool: None, descend: true, aim: a.get("aim", 1), vary: a.get("vary", 0) == 1, hop: a.get("hop", 0.0), repair: a.get("repair", 100), hop_near: a.get("hopnear", 8), hop_tries: a.get("hoptries", 4), long: a.get("long", 5.0), short: a.get("short", 1000), fixed, slack: a.get("slack", 0.0), zwalk: a.get("zwalk", 0) == 1, zkick: a.get("zkick", 0.0), zhop: a.get("zhop", 1) == 1, rawlong: a.get("rawlong", 0) == 1, far: a.get("far", 0.0), far_breadth: a.get("farb", "8,8,8,4".to_string()).split(',').map(|x| x.parse().unwrap()).collect() }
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
    let mut c = cfg(a, d.n());
    for b in &mut c.breadth { *b = (*b).min(k); }
    let t_cand = begin.elapsed().as_secs_f64();
    let start: String = a.get("start", "greedy".into());
    let tour = match start.as_str() {
        _ if FROM.get().is_some() => FROM.get().unwrap().clone(),
        _ if a.0.contains_key("init") => a.0["init"].split(' ').map(|x| x.parse().unwrap()).collect(), // ticket 20
        "greedy" if D::DIRECTED => asym::greedy(d, &cand, k),
        // `--zstart 1`: the dummy city takes part like any other (ticket 17)
        "greedy" => geo::greedy(d, pts, &cand, k, if D::DUMMY && a.get("zstart", 0) == 0 { d.n() as u32 - 1 } else { u32::MAX }),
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
    let plain = !D::DIRECTED && !D::SKEW; // ticket 14: those run on the array only
    if a.get("eax", 0) == 1 {
        assert!(plain && !D::LOCKS && !D::DUMMY, "--eax 1 is for symmetric round trips");
        return eax::run(d, pts.expect("--eax 1 needs coordinates"), &cand, k, &c, a, budget, begin, &mut rng);
    }
    if plain && runs > 1 { return merged(d, tour, &cand, k, c, a, budget, runs, begin, &mut rng); }
    let threads = a.get("threads", 0usize);
    if plain && threads > 0 && d.n() >= 1000 * threads { return parallel(d, tour, &cand, k, c, a, budget, threads, begin, &mut rng); }
    let region = a.get("region", 0usize);
    if plain && region > 0 && d.n() > region * 3 / 2 { return regions(d, tour, &cand, k, c, a, budget, region, begin, &mut rng); }
    if plain && a.get("list", 0) == 1 { single::<D, List>(d, tour, &cand, k, c, a, budget, begin, t_cand, t_start, &mut rng) }
    else { single::<D, Array>(d, tour, &cand, k, c, a, budget, begin, t_cand, t_start, &mut rng) }
}
fn single<D: Cost, T: Tour>(d: &D, tour: Vec<u32>, cand: &[(f64, u32)], k: usize, c: Cfg, a: &Args, budget: f64, begin: Instant, t_cand: f64, t_start: f64, rng: &mut Rng) -> Vec<u32> {
    let mut s = Search::<D, T>::new(d, tour, cand, k, c);
    s.scale = a.get("scale", d.scale().unwrap_or(s.scale));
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

/// Ticket 19: cut the tour into one piece per thread and search each piece as a path with fixed ends. A piece keeps
/// its cities and its ends, so the pieces always join back into one tour. The cuts move from round to round.
fn parallel<D: Cost>(d: &D, tour: Vec<u32>, cand: &[(f64, u32)], k: usize, c: Cfg, a: &Args, budget: f64, threads: usize, begin: Instant, rng: &mut Rng) -> Vec<u32> {
    let n = d.n();
    let mut s = Search::<D, Array>::new(d, tour, cand, k, Cfg { maxkicks: 0, ..c.clone() });
    s.scale = a.get("scale", s.scale);
    s.run(begin, budget, rng);
    let (t0, eps, scale, mut tour) = (s.st.descent_s, s.eps, s.scale, s.tour.order());
    let (rounds, mut kicks) = (a.get("rounds", 5usize), 0);
    let len = (budget - t0) / rounds as f64;
    let serial = a.get("serial", 0.0); // share of each round in which one thread searches the whole tour
    let (mut owner, mut local) = (vec![0u32; n], vec![0u32; n]);
    for r in 0..if t0 > 0.0 { rounds } else { 0 } {
        let (end, round_end) = (t0 + len * (r as f64 + 1.0 - serial), t0 + len * (r + 1) as f64);
        if begin.elapsed().as_secs_f64() >= end { continue; }
        tour.rotate_left(rng.below(n));
        // Cities of a piece keep their global order (along the Hilbert curve), for the cache.
        let mut ids: Vec<Vec<u32>> = vec![vec![]; threads];
        let size = n.div_ceil(threads);
        for (i, &x) in tour.iter().enumerate() { owner[x as usize] = (i / size) as u32; }
        for x in 0..n { let w = &mut ids[owner[x] as usize]; local[x] = w.len() as u32; w.push(x as u32); }
        let (owner, local, c) = (&owner, &local, &c);
        kicks += std::thread::scope(|sc| {
            let jobs: Vec<_> = tour.chunks_mut(size).zip(&ids).enumerate().map(|(w, (piece, ids))| {
                let seed = rng.next() | 1;
                sc.spawn(move || {
                    let m = piece.len();
                    let order: Vec<u32> = piece.iter().map(|&x| local[x as usize]).collect();
                    let (first, last) = (order[0], order[m - 1]);
                    let mut lock = vec![[u32::MAX; 2]; m];
                    (lock[first as usize][0], lock[last as usize][0]) = (last, first);
                    let mut cs = Vec::with_capacity(m * k);
                    for (i, &x) in ids.iter().enumerate() {
                        cs.extend(cand[x as usize * k..][..k].iter().filter(|e| e.0.is_finite() && owner[e.1 as usize] == w as u32).map(|e| (e.0, local[e.1 as usize])));
                        cs.resize((i + 1) * k, (f64::INFINITY, i as u32));
                    }
                    let rd = Region { d: d.pick(ids), lock };
                    let mut q = Search::<_, Array>::new(&rd, order, &cs, k, Cfg { cool: Some((t0, budget)), descend: false, ..c.clone() });
                    (q.eps, q.scale) = (eps, scale);
                    q.run(begin, end, &mut Rng(seed));
                    let out = q.tour.order();
                    let at = out.iter().position(|&x| x == first).unwrap();
                    let back = out[(at + 1) % m] == last;
                    for j in 0..m { piece[j] = ids[out[(at + if back { m - j } else { j }) % m] as usize]; }
                    assert_eq!((piece[0], piece[m - 1]), (ids[first as usize], ids[last as usize]));
                    q.st.kicks
                })
            }).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).sum::<u64>()
        });
        if serial > 0.0 {
            let mut q = Search::<D, Array>::new(d, std::mem::take(&mut tour), cand, k, Cfg { cool: Some((t0, budget)), descend: false, ..c.clone() });
            (q.eps, q.scale) = (eps, scale);
            q.run(begin, round_end, rng);
            kicks += q.st.kicks;
            tour = q.tour.order();
        }
    }
    let mut seen = vec![false; n];
    for &x in &tour { assert!(!std::mem::replace(&mut seen[x as usize], true)); }
    eprintln!("n={n} cost={} wall={:.3} descent_s: {t0} kicks: {kicks}", length(d, &tour) - d.shift(), begin.elapsed().as_secs_f64());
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
        let mut f = Search::<D, Array>::new(d, t, cand, k, Cfg { temp: c.temp * a.get("retemp", 0.2), hop_temp: c.hop_temp.map(|t| t * a.get("retemp", 0.2)), ..c });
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
    let mut f = Search::<D, Array>::new(d, s.tour.order(), cand, k, Cfg { temp: c.temp * a.get("retemp", 0.2), hop_temp: c.hop_temp.map(|t| t * a.get("retemp", 0.2)), ..c });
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
    let z = if D::DUMMY { n as u32 } else { u32::MAX };
    let (d, sets) = geo::prices(d, &sparse, kw, k + D::DUMMY as usize, a.get("ascent", 50), a.get("share_ascent", 0.2) * a.get("budget", 1.0), a.get("step", 0.1), a.get("decay", 0.01), a.get("weight", 0.0));
    let own = if q > 0 { geo::candidates(&d.d, pts, 4 * q, q) } else { vec![] };
    let mut cand = Vec::with_capacity(n * k);
    for c in 0..n {
        let mut s: Vec<u32> = sets[c].iter().copied().filter(|&x| x != z).take(a.get("alpha", 5)).collect();
        if q > 0 { for e in &own[c * 4 * q..][..4 * q] { if e.0.is_finite() && !s.contains(&e.1) && s.len() < k { s.push(e.1); } } }
        for &x in &sets[c] { if s.len() < k && !s.contains(&x) && x != z { s.push(x); } }
        geo::push_row(&d, c as u32, &s, k, &mut cand);
    }
    if D::DUMMY { // `--zcand`: which cities get the dummy as a candidate: all, own (none, it only has its own row), alpha (where it is among the best by alpha)
        let zc: String = a.get("zcand", "all".into());
        let hits = std::cell::Cell::new(0);
        geo::add_dummy(&d, &mut cand, k, &sets[n], |c| { let y = match zc.as_str() { "all" => true, "own" => false, _ => sets[c].iter().take(a.get("alpha", 5)).any(|&x| x == z) }; hits.set(hits.get() + y as usize); y });
        eprintln!("dummy: price {:.1}, in {} rows", d.pi[n], hits.get());
    }
    if a.get("price", 1) == 1 { solve(&d, Some(pts), cand, k, a, begin) } else {
        let mut plain = Vec::with_capacity(n * k);
        for c in 0..n { let s: Vec<u32> = cand[c * k..][..k].iter().filter(|e| e.0.is_finite()).map(|e| e.1).collect(); geo::push_row(&d.d, c as u32, &s, k, &mut plain); }
        solve(&d.d, Some(pts), plain, k, a, begin)
    }
}

/// Ticket 17, symmetric instances: `--path fixed|start|free --s CITY --e CITY`. The result begins at a fixed start.
/// `rows`: candidates among the real cities, if the caller has them already. (ticket 26)
fn path<D: Cost>(d: D, pts: Option<&[[f64; 2]]>, k: usize, q: usize, s: u32, e: u32, rows: Option<Vec<(f64, u32)>>, a: &Args, begin: Instant) -> Vec<u32> {
    let (n, z) = (d.n(), d.n() as u32);
    let big = if D::SKEW { n as f64 * d.largest() + 1.0 } else { 0.0 };
    let (mut t, first, last) = match a.0["path"].as_str() {
        "fixed" => (ends(Path::<_, false, true> { d, z, lock: [e, s], big }, pts, k, q, rows, a, begin), s, e),
        "start" => (ends(Path::<_, true, true> { d, z, lock: [z, s], big }, pts, k, q, rows, a, begin), s, z),
        _ => (ends(Path::<_, true, false> { d, z, lock: [z, z], big: 0.0 }, pts, k, q, rows, a, begin), z, z),
    };
    let i = t.iter().position(|&c| c == first).unwrap();
    t.rotate_left(i);
    if first != last && t[1] == last { t[1..].reverse(); }
    t.retain(|&c| c != z);
    t
}
fn ends<D: Cost, const Z: bool, const L: bool>(d: Path<D, Z, L>, pts: Option<&[[f64; 2]]>, k: usize, q: usize, rows: Option<Vec<(f64, u32)>>, a: &Args, begin: Instant) -> Vec<u32> {
    if let Some(p) = pts && a.get("ascent", 0) > 0 { return own_prices(d, p, k, q, a, begin); }
    let mut rows = rows.unwrap_or_else(|| match pts { Some(p) => geo::candidates(&d.d, p, k, q), None => spread_cands(&d.d, k) });
    if !Z { return solve(&d, pts, rows, k, a, begin); }
    // Without city prices the dummy alone gets one, in mean costs of a second cheapest edge. Best ends: cities whose second cheapest edge is dear.
    let n = d.d.n();
    let second = |c: u32| rows[c as usize * k + 1].0;
    let mut rank: Vec<u32> = (0..n as u32).collect();
    if a.get("zrow", 1) == 1 { rank.sort_by(|&x, &y| second(y).total_cmp(&second(x))); }
    let mut pi = vec![0.0; n + 1];
    pi[n] = a.get("zprice", 1.0) * (0..n as u32).map(second).sum::<f64>() / n as f64;
    let d = Priced { d, pi };
    let zc: String = a.get("zcand", "all".into());
    geo::add_dummy(&d, &mut rows, k, &rank, |_| zc != "own");
    solve(&d, pts, rows, k, a, begin)
}
/// Ticket 17, matrices. Without reversals every endpoint mode is a round trip on a changed matrix, without locks:
/// a fixed start and end become one city that is left like the start and entered like the end; a free end makes the way back
/// to the start free; two free ends need a dummy city.
fn atsp_path(n: usize, m: Vec<f64>, k: usize, a: &Args, begin: Instant) -> Vec<u32> {
    let (p, s, e) = (a.0["path"].clone(), a.get("s", 0usize), a.get("e", n - 1));
    let with = |flags: &str| { let mut o = a.0.clone(); let f: Vec<&str> = flags.split(' ').collect(); for p in f.chunks(2) { o.insert(p[0].into(), p[1].into()); } Args(o) };
    let like = "mode skew price 0 ascent 0 breadth 8,8,3 kick walk steps 10 temp 0.3";
    let k = k.min(n - 1);
    let raw = |t: &[u32]| t.windows(2).map(|w| m[w[0] as usize * n + w[1] as usize]).sum::<f64>();
    let skewed = |a: &Args| {
        let t = path(asym::Skewed::new(n, m.clone(), true).0, None, k, 0, s as u32, e as u32, None, a, begin);
        let r: Vec<u32> = t.iter().rev().copied().collect();
        if p == "free" && raw(&r) < raw(&t) { r } else { t }
    };
    let mode: String = a.get("mode", "auto".into());
    if mode == "both" || mode == "mix" { return both(n, m, k, a, begin, &p, s, e); }
    if mode == "auto" || mode == "sym" {
        if (0..n).all(|i| (0..i).all(|j| m[i * n + j] == m[j * n + i])) { return path(Matrix { n, m }, None, k, 0, s as u32, e as u32, None, &with(like), begin); }
        if asym::Skewed::new(n, m.clone(), false).1 < 1e-9 { return skewed(&with(like)); }
    }
    if mode == "skew" { return skewed(a); }
    let ids: Vec<usize> = match p.as_str() { "fixed" => (0..n).filter(|&c| c != e).collect(), "start" => (0..n).collect(), _ => (0..=n).collect() }; // the merged city is s
    let new: Vec<f64> = ids.iter().flat_map(|&i| ids.iter().map(move |&j| (i, j))).map(|(i, j)|
        if i == j || i == n || j == n { 0.0 } else if j == s && p == "start" { 0.0 } else if j == s && p == "fixed" { m[i * n + e] } else { m[i * n + j] }).collect();
    let got = std::cell::RefCell::new(None);
    let t = atsp(ids.len(), new, k, a, begin, Some(&|a: &Args| { *got.borrow_mut() = Some(skewed(a)); vec![] }));
    if let Some(t) = got.into_inner() { return t; }
    let mut t: Vec<u32> = t.into_iter().map(|c| ids[c as usize] as u32).collect();
    let i = t.iter().position(|&c| c as usize == if p == "free" { n } else { s }).unwrap();
    t.rotate_left(i);
    if p == "free" { t.remove(0); }
    if p == "fixed" { t.push(e as u32); }
    t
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
fn as_matrix<T: Copy + Into<f64> + Sync>(d: &impl Cost, f: impl Fn(f64) -> T, k: usize, a: &Args) -> Vec<u32> {
    let n = d.n() as u32;
    let m = Matrix { n: n as usize, m: (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| f(d.d(i, j))).collect() };
    let begin = Instant::now(); // like fast-tsp: the matrix is the input
    let c = if a.get("spread", 0) == 1 { spread_cands(&m, k) } else { matrix_cands(&m, k) };
    solve(&m, None, c, k, a, begin)
}

/// Asymmetric matrix (ticket 14). --mode conv (converted instance), dir (no reversals), skew (reversals, paid for exactly)
/// --price 0 none, 1 assignment, 2 assignment then 1-trees, 3 1-trees only; --alpha A: A candidates by alpha, the rest by cost;
/// --use 0: prices choose the candidates only. --mode auto: skew where the assignment bound is far below the 1-tree bound, else dir.
/// `alt`: what to do instead where the rule picks the search with reversals. (ticket 17)
fn atsp(n: usize, mut m: Vec<f64>, k: usize, a: &Args, begin: Instant, alt: Option<&dyn Fn(&Args) -> Vec<u32>>) -> Vec<u32> {
    if ["both", "mix"].contains(&a.get("mode", String::new()).as_str()) { return both(n, m, k, a, begin, "tour", 0, 0); }
    for i in 0..n { m[i * n + i] = 0.0; }
    let k = k.min(n - 1);
    let auto = a.get("mode", String::new()) == "auto";
    let with = |flags: &str| { let mut o = a.0.clone(); let f: Vec<&str> = flags.split(' ').collect(); for p in f.chunks(2) { o.insert(p[0].into(), p[1].into()); } Args(o) };
    let like = "mode skew price 0 breadth 8,8,3 kick walk steps 10 temp 0.3";
    let own = with("mode dir price 2 alpha 5 breadth 5,5,3,3 kick seg3 window 50 temp 0.1 ascent 300");
    let a = if auto { if alt.is_none() && asym::hidden(n, &m) { return atsp(n, m, k, &with(like), begin, None); } &own } else { a };
    let (mode, price, rounds, budget): (String, _, _, f64) = (a.get("mode", "conv".into()), a.get("price", 0), a.get("ascent", 100), a.get("budget", 1.0));
    if mode == "skew" {
        let (d, left) = asym::Skewed::new(n, m, false);
        eprintln!("largest skew {left:.3}");
        eprintln!("skewed at {:.3}", begin.elapsed().as_secs_f64());
        // Without any difference left, the plain symmetric search will do.
        return if left < 1e-9 && a.get("plain", 1) == 1 { symmetric(Matrix { n, m: { let mut m = d.m; for i in 0..n { for j in 0..i { m[i * n + j] = m[j * n + i]; } } m } }, k, a, begin) } else {
            let mut t = symmetric(&d, k, a, begin);
            if (0..n).map(|i| d.skew(t[i], t[(i + 1) % n])).sum::<f64>() > 0.0 { t.reverse(); }
            t
        };
    }
    let (mut out, mut into) = (vec![0.0; n], vec![0.0; n]);
    let mut b = 0.0;
    if price == 1 || price == 2 {
        let t0 = Instant::now();
        (out, into, b) = asym::assignment(n, &m, a.get("share_assign", 9e9) * budget);
        eprintln!("assignment {b:.0}, {:.3} s", t0.elapsed().as_secs_f64());
    }
    if price >= 2 {
        let tree = asym::ascent(n, &m, &mut out, &mut into, rounds, a.get("share_ascent", 0.2) * budget, a.get("step", 1.0), a.get("decay", 0.01));
        if auto && tree - b > a.get("autogap", 0.07) * tree { return if let Some(f) = alt { f(&with(like)) } else { atsp(n, m, k, &with(like), begin, None) }; }
    }
    // Moving an amount from all out-prices to all in-prices changes no arc, but it does change the forbidden edges of a converted instance.
    let c = (out.iter().sum::<f64>() - into.iter().sum::<f64>()) / (2 * n) as f64;
    for i in 0..n { out[i] -= c; into[i] += c; }
    // Whole multiples of a power of two add up without rounding when the costs are whole numbers.
    let g = 2f64.powi((m.iter().sum::<f64>() / (n * n) as f64).log2().floor() as i32 - 20);
    for x in out.iter_mut().chain(&mut into) { *x = (*x / g).round() * g; }
    let mut cand = asym::rows(n, &m, &out, &into, k, a.get("alpha", 0));
    let scale = asym::spread(&cand, k);
    if a.get("use", 1) == 0 {
        for (i, r) in cand.chunks_mut(k).enumerate() {
            for e in r.iter_mut().filter(|e| e.0.is_finite()) { e.0 = if i < n { m[i * n + e.1 as usize] } else { m[e.1 as usize * n + i - n] }; }
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        out.fill(0.0); into.fill(0.0);
    }
    if mode == "dir" {
        for i in 0..n { for j in 0..n { if i != j { m[i * n + j] += out[i] + into[j]; } } }
        let d = asym::Directed { n, m, shift: out.iter().chain(&into).sum(), scale };
        return solve(&d, None, cand, k, a, begin);
    }
    // converted: arrival copies come first and need arcs in
    let big = m.iter().cloned().fold(0.0, f64::max) * 100.0 + 1.0;
    let c: Vec<(f64, u32)> = if price == 0 { vec![] } else { cand[n * k..].iter().map(|e| (e.0, if e.0.is_finite() { e.1 + n as u32 } else { e.1 })).chain(cand[..n * k].iter().map(|e| (e.0, if e.0.is_finite() { e.1 } else { e.1 + n as u32 }))).collect() };
    let d = Converted { n, m, big };
    let t = if price == 0 { let c = matrix_cands(&d, k); solve(&d, None, c, k, a, begin) } else { solve(&Priced { d, pi: into.iter().chain(&out).copied().collect() }, None, c, k, a, begin) };
    // Keep one copy of each city, in travel direction (arrival before departure).
    let i = t.iter().position(|&c| c == 0).unwrap();
    let fwd = t[(i + 1) % (2 * n)] == n as u32;
    let mut r: Vec<u32> = t.into_iter().filter(|&c| (c as usize) < n).collect();
    if !fwd { r.reverse(); }
    r
}
/// Ticket 26: turns the matrix into the one on which the endpoint mode is a round trip without reversals (see `atsp_path`), in
/// place. Returns its size and the overwritten costs, which `from_trip` needs to undo it.
fn to_trip(n: usize, m: &mut Vec<f64>, p: &str, s: usize, e: usize) -> (usize, Vec<f64>) {
    let col = |m: &[f64], c: usize| (0..n).map(|i| m[i * n + c]).collect::<Vec<_>>();
    match p {
        "tour" => (n, vec![]),
        "start" => { let kept = col(m, s); for i in 0..n { m[i * n + s] = 0.0; } (n, kept) }
        "fixed" => { // the merged city is entered like e; row and column e go
            let kept = [col(m, s), col(m, e), m[e * n..][..n].to_vec()].concat();
            for i in 0..n { m[i * n + s] = m[i * n + e]; }
            m[s * n + s] = 0.0;
            let mut to = 0;
            for i in (0..n).filter(|&i| i != e) { for (lo, hi) in [(0, e), (e + 1, n)] { m.copy_within(i * n + lo..i * n + hi, to); to += hi - lo; } }
            m.truncate(to);
            (n - 1, kept)
        }
        _ => { // a dummy city n; rows move back to front
            m.resize((n + 1) * (n + 1), 0.0);
            for i in (0..n).rev() { m.copy_within(i * n..(i + 1) * n, i * (n + 1)); m[i * (n + 1) + n] = 0.0; }
            m[n * (n + 1)..].fill(0.0);
            (n + 1, vec![])
        }
    }
}
fn from_trip(n: usize, m: &mut Vec<f64>, p: &str, s: usize, e: usize, kept: &[f64]) {
    let set = |m: &mut [f64], c: usize, v: &[f64]| for i in 0..n { m[i * n + c] = v[i]; };
    match p {
        "tour" => {}
        "start" => set(m, s, kept),
        "fixed" => {
            let mut at = m.len();
            m.resize(n * n, 0.0);
            for i in (0..n).rev().filter(|&i| i != e) { for (lo, hi) in [(e + 1, n), (0, e)] { at -= hi - lo; m.copy_within(at..at + hi - lo, i * n + lo); } }
            m[e * n..][..n].copy_from_slice(&kept[2 * n..]);
            set(m, s, &kept[..n]);
            set(m, e, &kept[n..2 * n]);
        }
        _ => { for i in 1..n { m.copy_within(i * (n + 1)..i * (n + 1) + n, i * n); } m.truncate(n * n); }
    }
}
/// Ticket 20, `--mode both`: both searches for `--probe` of the remaining time each, then the better one goes on from its tour.
/// `--mode mix`: only where the assignment bound is far below the 1-tree bound; elsewhere reversals never won.
/// `p`, `s`, `e`: "tour", or the endpoint mode with its ends. The search without reversals then runs on the changed matrix, the
/// one with reversals on the original with a locked edge or a dummy city. (ticket 26)
fn both(n: usize, mut m: Vec<f64>, k: usize, a: &Args, begin: Instant, p: &str, s: usize, e: usize) -> Vec<u32> {
    for i in 0..n { m[i * n + i] = 0.0; }
    let tour = p == "tour";
    let k = k.min(n - 1 - (p == "fixed") as usize);
    let with = |flags: &str| { let mut o = a.0.clone(); let f: Vec<&str> = flags.split(' ').collect(); for p in f.chunks(2) { o.insert(p[0].into(), p[1].into()); } o };
    let (like, own) = (with("price 0 breadth 8,8,3 kick walk steps 10 temp 0.3"), with("breadth 5,5,3,3 kick seg3 window 50 temp 0.1"));
    if (tour || a.get("hid", 1) == 1) && asym::hidden(n, &m) { // `--hid 0`: paths try both searches there as well
        let mut o = like; o.insert("mode".into(), if tour { "skew" } else { "auto" }.into());
        return if tour { atsp(n, m, k, &Args(o), begin, None) } else { atsp_path(n, m, k, &Args(o), begin) };
    }
    if p == "free" { m.reserve_exact(2 * n + 1); }
    let (nt, kept) = to_trip(n, &mut m, p, s, e);
    let budget = a.get("budget", 1.0);
    let (mut out, mut into, b) = asym::assignment(nt, &m, a.get("share_assign", 9e9) * budget);
    let tree = asym::ascent(nt, &m, &mut out, &mut into, 300, 0.2 * budget, 1.0, 0.01);
    let c = (out.iter().sum::<f64>() - into.iter().sum::<f64>()) / (2 * nt) as f64;
    let g = 2f64.powi((m.iter().sum::<f64>() / (nt * nt) as f64).log2().floor() as i32 - 20);
    for i in 0..nt { out[i] = ((out[i] - c) / g).round() * g; into[i] = ((into[i] + c) / g).round() * g; }
    let rows = asym::rows(nt, &m, &out, &into, k, 5);
    let (shift, scale) = (out.iter().chain(&into).sum::<f64>(), asym::spread(&rows, k));
    // One matrix for both searches, rewritten in place.
    let price = |m: &mut Vec<f64>, by: f64| for i in 0..nt { for j in 0..nt { if i != j { m[i * nt + j] += by * (out[i] + into[j]); } } };
    let until = |end: f64, flags: &HashMap<String, String>, from: Option<&[u32]>| {
        let mut o = flags.clone();
        o.insert("budget".into(), end.to_string());
        if let Some(t) = from { o.insert("init".into(), t.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")); }
        Args(o)
    };
    // From the round trip on the changed matrix to the path.
    let open = |mut t: Vec<u32>| {
        if tour { return t; }
        if p == "fixed" { for c in &mut t { *c += (*c as usize >= e) as u32; } }
        let first = if p == "free" { n } else { s };
        let i = t.iter().position(|&c| c as usize == first).unwrap();
        t.rotate_left(i);
        if p == "free" { t.remove(0); }
        if p == "fixed" { t.push(e as u32); }
        t
    };
    let (t0, probe) = (begin.elapsed().as_secs_f64(), a.get("probe", 0.1));
    let ends = [1.0, 2.0].map(|x| t0 + x * probe * (budget - t0));
    price(&mut m, 1.0);
    let dir = asym::Directed { n: nt, m, shift, scale };
    if a.get("mode", String::new()) == "mix" && tree - b <= a.get("autogap", 0.07) * tree { return open(solve(&dir, None, rows, k, &until(budget, &own, None), begin)); }
    let x = solve(&dir, None, rows.clone(), k, &until(ends[0], &own, None), begin);
    let cx = length(&dir, &x) - shift;
    let mut m = dir.m;
    price(&mut m, -1.0);
    from_trip(n, &mut m, p, s, e, &kept);
    let skew = asym::Skewed::new(n, m, !tour).0;
    let near = spread_cands(&skew, k);
    // Tour or path in its cheaper direction, and its cost.
    let reversing = |a: &Args| {
        let mut t = if tour { solve(&skew, None, near.clone(), k, a, begin) } else { path(&skew, None, k, 0, s as u32, e as u32, Some(near.clone()), a, begin) };
        let (mut c, mut w) = (0.0, 0.0);
        for i in tour as usize ^ 1..n { let (x, y) = (t[(i + n - 1) % n], t[i]); c += skew.d(x, y); w += skew.skew(x, y); }
        if w > 0.0 && (tour || p == "free") { t.reverse(); w = -w; }
        (t, c + w)
    };
    // Whatever the rewriting took counts for neither.
    let (y, cy) = reversing(&until(begin.elapsed().as_secs_f64() + ends[1] - ends[0], &like, None));
    eprintln!("both: {cx} without, {cy} with reversals, at {:.3}", begin.elapsed().as_secs_f64());
    if cy < cx {
        let mut from = y.clone();
        if p == "start" || p == "free" { from.push(n as u32); }
        let (z, cz) = reversing(&until(budget, &like, Some(&from)));
        return if cz < cy { z } else { y };
    }
    let mut m = skew.back();
    if p == "free" { m.reserve_exact(2 * n + 1); }
    to_trip(n, &mut m, p, s, e);
    price(&mut m, 1.0);
    let dir = asym::Directed { n: nt, m, shift, scale };
    let z = solve(&dir, None, rows, k, &until(budget, &own, Some(&x)), begin);
    open(if length(&dir, &z) - shift < cx { z } else { x })
}
/// A symmetric matrix, or the symmetric part of one: `--price 1` adds prices from spanning trees, as for coordinates.
fn symmetric<D: Cost>(d: D, k: usize, a: &Args, begin: Instant) -> Vec<u32> {
    let n = d.n();
    if a.get("price", 0) == 0 { let c = spread_cands(&d, k); return solve(&d, None, c, k, a, begin); }
    let kw = a.get("wide", 12usize).min(n - 1);
    let sparse = spread_cands(&d, kw);
    let (d, sets) = geo::prices(d, &sparse, kw, k, a.get("ascent", 100), a.get("share_ascent", 0.2) * a.get("budget", 1.0), a.get("step", 1.0), a.get("decay", 0.01), a.get("weight", 0.0));
    let mut cand = Vec::with_capacity(n * k);
    for c in 0..n {
        let mut s: Vec<u32> = sets[c].iter().copied().take(a.get("alpha", 5)).collect();
        for e in &sparse[c * kw..][..kw] { if e.0.is_finite() && !s.contains(&e.1) && s.len() < k { s.push(e.1); } }
        geo::push_row(&d, c as u32, &s, k, &mut cand);
    }
    solve(&d, None, cand, k, a, begin)
}

fn main() {
    let begin = Instant::now();
    let mut it = std::env::args().skip(1);
    let file = it.next().expect("FILE");
    let mut m = HashMap::new();
    while let Some(k) = it.next() { m.insert(k.trim_start_matches("--").to_string(), it.next().expect("value")); }
    let a = Args(m);
    if file == "selftest" { if a.get("part", 0) == 0 { asymtest(&a); eaxtest(&a); } return selftest(&a); }
    if file == "asymtest" { return asymtest(&a); }
    if file == "pathtest" { return pathtest(&a); }
    if file == "eaxtest" { return eaxtest(&a); }
    let (k, q) = (a.get("cand", 10usize), a.get("quad", 0usize));
    // ticket 20: `.bin` holds the size and the costs as u32, read in pieces, so that the matrix is the only large thing in memory
    let text = if file.ends_with(".bin") { String::new() } else { std::fs::read_to_string(&file).unwrap() };
    let tour = if file.ends_with(".bin") {
        use std::io::Read;
        let mut f = std::fs::File::open(&file).unwrap();
        let mut b = vec![0u8; 1 << 20];
        f.read_exact(&mut b[..4]).unwrap();
        let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        let mut m = Vec::with_capacity(n * n);
        while m.len() < n * n { let l = b.len().min(4 * (n * n - m.len())); f.read_exact(&mut b[..l]).unwrap(); m.extend(b[..l].chunks_exact(4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as f64)); }
        eprintln!("loaded in {:.3} s", begin.elapsed().as_secs_f64());
        let begin = Instant::now(); // the matrix is the input
        if a.0.contains_key("path") { atsp_path(n, m, k, &a, begin) } else { atsp(n, m, k, &a, begin, None) }
    } else if file.ends_with(".mat") {
        let mut v = text.split_ascii_whitespace();
        let n: usize = v.next().unwrap().parse().unwrap();
        v.next();
        let m: Vec<f64> = v.take(n * n).map(|x| x.parse().unwrap()).collect();
        if a.0.contains_key("path") { atsp_path(n, m, k, &a, begin) } else { atsp(n, m, k, &a, begin, None) }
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
        let end = |k: &str, x: usize| inner[a.get(k, x)];
        let t = match (mode.as_str(), ceil) {
            (_, false) if a.0.contains_key("path") => path(Plane::<f64, 1>(pts.clone()), Some(&pts), k, q, end("s", 0), end("e", ord.len() - 1), None, &a, begin),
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

/// Ticket 14: every mode on small random matrices, moves checked against a full rescore, results against dynamic programming.
fn asymtest(a: &Args) {
    let mut rng = Rng(11);
    let mut missed = HashMap::<String, usize>::new();
    for round in 0..60 {
        let n = if round < 45 { 8 + round % 4 } else { 60 };
        let (kind, side) = (round % 3, [5, 50, 1000][round / 3 % 3]);
        let p: Vec<[f64; 3]> = (0..n).map(|_| [rng.below(side) as f64, rng.below(side) as f64, rng.below(side) as f64]).collect();
        let m: Vec<f64> = (0..n * n).map(|x| { let (i, j) = (x / n, x % n); if i == j { return 0.0; } let dist = ((p[i][0] - p[j][0]).abs() + (p[i][1] - p[j][1]).abs()) + p[i][2]; // symmetric up to prices
            match kind { 0 => dist, 1 => dist + rng.below(side / 3 + 1) as f64, _ => rng.below(side) as f64 } }).collect();
        let best = (n < 12).then(|| { // dp[set][last], from city 0
            let f = 1 << (n - 1);
            let mut dp = vec![f64::INFINITY; f * n];
            for j in 1..n { dp[(1 << (j - 1)) * n + j] = m[j]; }
            for s in 1..f { for j in 1..n { let w = dp[s * n + j]; if w.is_finite() { for x in 1..n { if s >> (x - 1) & 1 == 0 { let e = &mut dp[(s | 1 << (x - 1)) * n + x]; *e = e.min(w + m[j * n + x]); } } } } }
            (1..n).map(|j| dp[(f - 1) * n + j] + m[j * n]).fold(f64::INFINITY, f64::min)
        });
        for (mode, price, alpha) in [("conv", 0, 0), ("conv", 2, 5), ("dir", 0, 0), ("dir", 1, 0), ("dir", 2, 5), ("skew", 0, 0), ("skew", 1, 5), ("auto", 0, 0), ("both", 0, 0), ("mix", 0, 0)] { for hop in [0.0, 0.3] {
            if mode == "conv" && hop > 0.0 { continue; }
            let mut o = a.0.clone();
            for (k, v) in [("mode", mode.to_string()), ("price", price.to_string()), ("alpha", alpha.to_string()), ("hop", hop.to_string()), ("plain", "0".into()), ("repair", "0".into()), ("long", "0.5".into()), ("breadth", if mode == "skew" { "7,7" } else { "7,7,5,3" }.into()),
                ("kick", "walk".into()), ("steps", "3".into()), ("check", "1".into()), ("maxkicks", if n < 12 { "1000" } else { "300" }.into()), ("budget", "9".into()), ("temp", "0.5".into()), ("fixed", "1".into()), ("slack", "1".into())] { o.insert(k.into(), v); }
            let t = atsp(n, m.clone(), 7, &Args(o), Instant::now(), None);
            let mut u = t.clone(); u.sort_unstable();
            assert!(u.iter().copied().eq(0..n as u32), "not a tour");
            let c = (0..n).map(|i| m[t[i] as usize * n + t[(i + 1) % n] as usize]).sum::<f64>();
            if let Some(b) = best { assert!(c >= b - 1e-6, "below the optimum"); *missed.entry(format!("{mode} {price} hop {hop}")).or_default() += (c > b + 1e-6) as usize; }
        } }
        let (o, i, b) = asym::assignment(n, &m, 9e9);
        for x in 0..n * n { assert!(x % (n + 1) == 0 || m[x] + o[x / n] + i[x % n] > -1e-6, "assignment prices"); }
        if let Some(best) = best { assert!(b <= best + 1e-6, "assignment bound"); }
    }
    for n in [3, 40, 100] { // ticket 20: the matrix survives both rewrites, and `hidden` agrees with what `Skewed` finds
        let m: Vec<f64> = (0..n * n).map(|x| if x % (n + 1) == 0 { 0.0 } else { rng.below(1000) as f64 }).collect();
        let s: Vec<f64> = (0..n * n).map(|x| if x % (n + 1) == 0 { 0.0 } else { m[(x / n).min(x % n) * n + (x / n).max(x % n)] + m[x / n] + 7.0 }).collect();
        for (m, h) in [(&m, n < 3), (&s, true)] {
            let (d, left) = asym::Skewed::new(n, m.clone(), false);
            assert!(asym::hidden(n, m) == h && (left < 1e-9) == h && d.back().iter().zip(m).all(|(a, b)| (a - b).abs() < 1e-9));
        }
    }
    eprintln!("asymtest ok; optimum missed, of 45: {missed:?}");
}

/// Ticket 17: every endpoint mode on small random instances of 12 to 14 cities, each move checked against a full rescore, the
/// result against dynamic programming on the original costs; and 60 to 100 cities without it.
fn pathtest(a: &Args) {
    let mut rng = Rng(17);
    let mut missed = std::collections::BTreeMap::<String, (usize, usize, f64)>::new();
    for round in 0..a.get("rounds", 60usize) {
        let n = if round % 6 < 5 { 12 + round % 3 } else { 60 + rng.below(40) };
        let (kind, side) = (round % 4, [3, 50, 1000][round / 4 % 3]);
        let pts: Vec<[f64; 2]> = (0..n).map(|_| if kind == 1 { let c = rng.below(3) as f64 * 700.0; [c + rng.below(20) as f64, c * 0.5 + rng.below(20) as f64] } else { [rng.below(side) as f64, rng.below(side) as f64] }).collect();
        let sym: Vec<f64> = { let d = Plane::<f64, 1>(pts.clone()); (0..n * n).map(|x| d.d((x / n) as u32, (x % n) as u32)).collect() };
        let up: Vec<f64> = (0..n).map(|_| rng.below(side) as f64).collect();
        // asymmetric: symmetric up to prices, somewhat asymmetric, random
        let asy: Vec<f64> = (0..n * n).map(|x| { let (i, j) = (x / n, x % n); if i == j { 0.0 } else { match round % 3 { 0 => sym[x] + up[i], 1 => sym[x] + rng.below(side / 2 + 1) as f64, _ => rng.below(side) as f64 } } }).collect();
        let (s, e) = (rng.below(n), rng.below(n - 1));
        let e = if e >= s { e + 1 } else { e };
        for p in ["tour", "fixed", "start", "free"] {
            { // ticket 26: the changed matrix is right, and the original survives it
                let mut m = asy.clone();
                let (nt, kept) = to_trip(n, &mut m, p, s, e);
                assert_eq!(m.len(), nt * nt);
                let id = |c: usize| if p == "fixed" { c + (c >= e) as usize } else { c };
                for i in 0..nt { for j in 0..nt {
                    let (x, y) = (id(i), id(j));
                    let want = if i == j || x == n || y == n || (p == "start" && y == s) { 0.0 } else { asy[x * n + if p == "fixed" && y == s { e } else { y }] };
                    assert_eq!(m[i * nt + j], want, "{p}: changed matrix");
                } }
                from_trip(n, &mut m, p, s, e, &kept);
                assert!(m == asy, "{p}: original matrix lost");
            }
            let best = |m: &[f64]| { // dp[set][last]
                if n > 14 { return f64::NEG_INFINITY; }
                let mut dp = vec![f64::INFINITY; (1 << n) * n];
                for c in 0..n { if p == "free" || c == s { dp[(1 << c) * n + c] = 0.0; } }
                for set in 1..1 << n { for j in 0..n { let w = dp[set * n + j]; if w.is_finite() { for x in 0..n { if set >> x & 1 == 0 { let v = &mut dp[(set | 1 << x) * n + x]; *v = v.min(w + m[j * n + x]); } } } } }
                (0..n).filter(|&c| p != "fixed" || c == e).map(|c| dp[((1 << n) - 1) * n + c] + if p == "tour" { m[c * n + s] } else { 0.0 }).fold(f64::INFINITY, f64::min)
            };
            let (bs, ba) = (best(&sym), best(&asy));
            let common = "check 1 fixed 1 budget 9 breadth 8,8,3 kick walk steps 10 temp 0.3 long 0.5 repair 0";
            for (name, more) in [("points, prices", "ascent 100 step 1 zcand alpha hop 0.3"), ("points, prices, all rows", "ascent 100 step 1 zcand all hop 0.3"), ("points, prices, own row, greedy with dummy", "ascent 100 step 1 zcand own zstart 1 zhop 0 hop 0.3"),
                ("points", "hop 0.3"), ("points, dummy price 0", "zprice 0 zrow 0 zstart 1"), ("symmetric matrix", "mode sym"), ("no reversals", "mode dir price 2 alpha 5 breadth 5,5,3,3 kick seg3"), ("no reversals, no prices", "mode dir price 0 alpha 0 breadth 8,8 kick seg3"), ("reversals", "mode skew price 0 hop 0.3"), ("auto", "mode auto"), ("both", "mode both"), ("mix", "mode mix")] {
                if p == "tour" && !["points, prices, all rows", "points", "auto", "both", "mix"].contains(&name) { continue; }
                let mut o = a.0.clone();
                for f in [common, more] { let f: Vec<&str> = f.split(' ').collect(); for c in f.chunks(2) { o.insert(c[0].into(), c[1].into()); } }
                for (key, v) in [("path", p.to_string()), ("s", s.to_string()), ("e", e.to_string()), ("maxkicks", if n > 14 { "300" } else { "2000" }.into())] { o.insert(key.into(), v); }
                let o = Args(o);
                let (m, b) = if name.starts_with("points") || name == "symmetric matrix" { (&sym, bs) } else { (&asy, ba) };
                let t = if p == "tour" && ["auto", "both", "mix"].contains(&name) { atsp(n, m.clone(), 8, &o, Instant::now(), None) }
                    else if p == "tour" { let d = Plane::<f64, 1>(pts.clone()); if name == "points" { let c = geo::candidates(&d, &pts, 8, 2); solve(&d, Some(&pts), c, 8, &o, Instant::now()) } else { own_prices(d, &pts, 8, 2, &o, Instant::now()) } }
                    else if name.starts_with("points") { path(Plane::<f64, 1>(pts.clone()), Some(&pts), 8, 2, s as u32, e as u32, None, &o, Instant::now()) } else { atsp_path(n, m.clone(), 8, &o, Instant::now()) };
                let mut u = t.clone(); u.sort_unstable();
                assert!(u.iter().copied().eq(0..n as u32), "{name}, {p}: not a path");
                assert!(p == "free" || p == "tour" || t[0] as usize == s, "{name}, {p}: wrong start");
                assert!(p != "fixed" || t[n - 1] as usize == e, "{name}, {p}: wrong end");
                if n > 14 { continue; }
                let c = t.windows(2).map(|w| m[w[0] as usize * n + w[1] as usize]).sum::<f64>() + if p == "tour" { m[t[n - 1] as usize * n + t[0] as usize] } else { 0.0 };
                assert!(c >= b - 1e-6, "{name}, {p}: {c} is below the optimum {b}");
                let r = missed.entry(format!("{name}, {p}")).or_default();
                r.0 += 1; r.1 += (c > b + 1e-6) as usize; r.2 = r.2.max(c / b - 1.0);
            }
        }
    }
    for (k, (n, x, w)) in missed { println!("{k:60} {x} of {n} missed, worst {:.1}%", 100.0 * w); }
    println!("pathtest ok");
}

/// Closing the gaps, ticket 06: route kicks with their own temperature, and edge assembly crossover.
fn eaxtest(a: &Args) {
    let with = |flags: &str| { let mut o = a.0.clone(); let f: Vec<&str> = flags.split(' ').collect(); for p in f.chunks(2) { o.insert(p[0].into(), p[1].into()); } Args(o) };
    let mut rng = Rng(23);
    // At temperature 0 no kick may make the tour longer, until route kicks get a temperature of their own.
    let pts: Vec<[f64; 2]> = (0..200).map(|i| [(i % 8 * 500 + rng.below(60)) as f64, (i % 5 * 400 + rng.below(60)) as f64]).collect();
    let d = Plane::<f64, 1>(pts.clone());
    let cand = geo::candidates(&d, &pts, 8, 2);
    let worse = |flags: &str| {
        let mut s = Search::<_, Array>::new(&d, geo::greedy(&d, Some(&pts), &cand, 8, u32::MAX), &cand, 8, cfg(&with(&format!("budget 9 fixed 1 maxkicks 2000 check 1 breadth 8,8,3 kick walk hop 0.6 repair 0 long 0.5 {flags}")), 200));
        s.run(Instant::now(), 9.0, &mut Rng(5));
        assert!(s.st.hops > 0);
        s.st.hops_worse
    };
    assert_eq!(worse("temp 0"), 0, "a dearer tour was kept");
    assert!(worse("temp 0 hoptemp 4") > 0, "--hoptemp changes nothing");
    // The library's rule: 4 mean edges per millisecond per city, at most 4, and never below the temperature of local kicks.
    for (flags, n, want) in [("budget 10", 10000, 4.0), ("budget 60", 3000, 4.0), ("budget 1", 10000, 0.4), ("budget 1 temp 0.5", 10000, 0.5)] {
        assert_eq!(cfg(&with(&format!("hoptemp 4 {flags}")), n).hop_temp, Some(want), "{flags}");
    }
    // Tours 0-1-2-3-4 and 0-2-1-3-4 have the edges 12, 34 and 40 in common.
    let two = [vec![0, 1, 2, 3, 4], vec![0, 2, 1, 3, 4]].map(|t| eax::Member::new(0.0, t));
    assert_eq!(eax::shared(&two), 0.6);
    // The population fits the time, from 20 to the 300 of the papers.
    for (budget, n, want) in [(600.0, 10000, 300), (60.0, 3000, 300), (60.0, 10000, 120), (1.0, 10000, 20)] { for grow in [false, true] { assert_eq!(eax::population(budget, n, grow), want, "{budget} s, {n} cities"); } }
    // With `--grow 1`, a tour through three times as many cities takes nine times as long, not three times.
    for (grow, want) in [(false, 200), (true, 67)] { assert_eq!(eax::population(300.0, 30000, grow), want); }
    // `--block2 1`: tour 0-1-...-7 with 12 turned around (cycle 0) and with 56 turned around (cycle 1). Only at 4 and 7 does an edge of
    // one cycle meet one of the other, over the shared edges 34 and 70. So each cycle alone leaves two such cities, and both together none.
    let (x, y) = (eax::Member::new(0.0, (0..8).collect()), eax::Member::new(0.0, vec![0, 2, 1, 3, 4, 6, 5, 7]));
    let m = eax::Contacts::new(&x, &y, &[vec![0, 1, 3, 2], vec![4, 5, 7, 6]]);
    assert_eq!((m.alone, m.meet), (vec![2, 2], vec![vec![(1, 2)], vec![(0, 2)]]));
    // A child that costs what the second parent does is a copy of it only if it takes at least half of the difference.
    for (cost, exchanged, want) in [(5.0, 4, true), (5.0, 2, true), (5.0, 1, false), (4.0, 4, false)] { assert_eq!(eax::copies(cost, 5.0, exchanged, 4, 1e-6), want, "{cost} {exchanged}"); }
    // EAX on small instances: every child is checked against a full rescore, and the result is the optimum. The search that makes the
    // first tours only knows the nearest neighbour here, or it would find the optimum alone.
    let mut missed = vec![];
    for round in 0..60 {
        let n = 5 + round % 9;
        let side = [3, 30, 1000][round % 3]; // side 3: many duplicate cities
        let pts: Vec<[f64; 2]> = (0..n).map(|_| [rng.below(side) as f64, rng.below(side) as f64]).collect();
        let d = Plane::<f64, 1>(pts.clone());
        let k = 7.min(n - 1);
        let mut dp = vec![f64::INFINITY; (1 << n) * n]; // dp[set][last], from city 0
        dp[n] = 0.0;
        for set in 1..1 << n { for j in 0..n { let w = dp[set * n + j]; if w.is_finite() { for x in 0..n { if set >> x & 1 == 0 { let v = &mut dp[(set | 1 << x) * n + x]; *v = v.min(w + d.d(j as u32, x as u32)); } } } } }
        let best = (0..n).map(|j| dp[((1 << n) - 1) * n + j] + d.d(j as u32, 0)).fold(f64::INFINITY, f64::min);
        for options in ["", " block2 1", " keepall 1", " block2 1 keepall 1 grow 1"] {
            let t = solve(&d, Some(&pts), geo::candidates(&d, &pts, k, 1), k, &with(&format!("eax 1 check 1 budget 9 pop 60 first random breadth 1 seed {}{options}", round + 1)), Instant::now());
            let mut u = t.clone(); u.sort_unstable();
            assert!(u.iter().copied().eq(0..n as u32), "not a tour");
            assert!(length(&d, &t) >= best, "below the optimum");
            if length(&d, &t) > best { missed.push((round, n, options, length(&d, &t) / best)); }
        }
    }
    // Other seeds miss one in about 90 with any of the options, if no first tour has the edges that it takes. So the options may miss one.
    for m in &missed { assert!(!m.2.is_empty() && missed.iter().filter(|x| x.2 == m.2).count() == 1, "optimum missed: {missed:?}"); }
    // Larger ones, where parents differ in many places at once: the children are still checked, and the best first tour gets shorter.
    for (n, clusters) in [(60, 0), (200, 0), (200, 6)] {
        let at: Vec<[f64; 2]> = (0..clusters).map(|_| [rng.below(9000) as f64, rng.below(9000) as f64]).collect();
        let pts: Vec<[f64; 2]> = (0..n).map(|i| if clusters == 0 { [rng.below(3000) as f64, rng.below(3000) as f64] } else { at[i % clusters].map(|x| x + rng.below(300) as f64) }).collect();
        let d = Plane::<f64, 1>(pts.clone());
        let cand = geo::candidates(&d, &pts, 8, 2);
        let flags = "eax 1 check 1 budget 60 pop 30 first random breadth 5";
        let cost = |more: &str| length(&d, &solve(&d, Some(&pts), cand.clone(), 8, &with(&format!("{flags} {more}")), Instant::now()));
        let (first, last) = (cost("gens 0"), cost("gens 9999"));
        assert!(last < first, "{n} cities: {first} before and {last} after the crossover");
        for more in ["block2 1", "keepall 1", "list 1", "block2 1 keepall 1 list 1 grow 1"] { let last = cost(&format!("gens 9999 {more}")); assert!(last < first, "{n} cities, {more}: {first} before and {last} after the crossover"); }
    }
    // The second stage begins where the first one stops improving, so it can only make the tour shorter, and sometimes does.
    let mut shorter = [0; 2]; // without and with `--block2 1`
    for seed in 1..=3 {
        let pts: Vec<[f64; 2]> = (0..1500).map(|_| [rng.below(3000) as f64, rng.below(3000) as f64]).collect();
        let d = Plane::<f64, 1>(pts.clone());
        let cand = geo::candidates(&d, &pts, 8, 2);
        let cost = |more: &str| length(&d, &solve(&d, Some(&pts), cand.clone(), 8, &with(&format!("eax 1 check 1 budget 60 pop 30 breadth 8,3 seed {seed} {more}")), Instant::now()));
        let one = cost("stages 1");
        for (block2, shorter) in shorter.iter_mut().enumerate() {
            let two = cost(&format!("block2 {block2}"));
            assert!(two <= one, "seed {seed}: {one} after the first stage and {two} after the second");
            *shorter += (two < one) as usize;
        }
    }
    assert!(shorter.iter().all(|&s| s > 0), "the second stage never helped: {shorter:?}");
    eprintln!("eaxtest ok");
}

/// Small instances with every move and undo checked against a full rescore. `--parts 4 --part 0..3` splits it. Needs BLOCK=2 or 3.
fn selftest(a: &Args) {
    let mut rng = Rng(7);
    let mut worst = 0.0f64;
    let (part, parts) = (a.get("part", 0usize), a.get("parts", 1usize));
    for _ in 0..if part == 0 { 300 } else { 0 } {
        let n = 5 + rng.below(8);
        let pts: Vec<[f64; 2]> = (0..n).map(|_| [rng.unit(), rng.unit()]).collect();
        let d = Plane::<f64, 0>(pts.clone());
        let c = geo::candidates(&d, &pts, n - 1, 0);
        let mut m = a.0.clone();
        for (k, v) in [("depth", "3"), ("breadth", "99,99"), ("check", "1")] { m.insert(k.into(), v.into()); }
        let mut cf = cfg(&Args(m), n);
        for b in &mut cf.breadth { *b = n - 1; }
        worst = worst.max(Search::<_, Array>::new(&d, (0..n as u32).collect(), &c, n - 1, cf.clone()).missed());
        worst = worst.max(Search::<_, List>::new(&d, (0..n as u32).collect(), &c, n - 1, cf).missed());
    }
    eprintln!("largest missed gain, in mean edges: {worst:e}");
    assert!(worst < 1e-6);
    for round in (0..400).filter(|r| r % parts == part) {
        rng = Rng(7 + 2 * round as u64);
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
