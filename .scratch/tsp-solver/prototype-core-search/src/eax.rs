//! Closing the gaps, ticket 06: edge assembly crossover (EAX), a genetic algorithm that combines tours of our own search.
//! Written from papers; the ticket names them and says where this differs. `copies` is an idea from the authors' program. Needs symmetric costs and at least 5 cities.
use crate::{Args, Cost, Rng, geo, length, search::{Cfg, Search}, tour::{Array, List, Tour}};
use std::time::Instant;

const NONE: u32 = u32::MAX;
/// Tabu search of the second stage: steps as in arXiv 2505.00803; how many random changes each step compares and how long a change
/// stays are our own choice.
const STEPS: usize = 20;
const OPTIONS: usize = 10;
const TENURE: usize = 5;
/// `--block2 1`, all from Nagata and Kobayashi 2013: steps in a row without a better block, and the most steps a change stays (at least 1, as in the authors' program; the paper says 0).
const PATIENCE: usize = 20;
const LONGEST_TENURE: usize = 10;
type Edge = (u32, u32);

pub struct Member { cost: f64, order: Vec<u32>, pos: Vec<u32> }
impl Member {
    pub fn new(cost: f64, order: Vec<u32>) -> Self {
        let mut pos = vec![0; order.len()];
        for (i, &c) in order.iter().enumerate() { pos[c as usize] = i as u32; }
        Member { cost, order, pos }
    }
    #[inline(always)] fn after(&self, i: usize) -> u32 { self.order[if i + 1 == self.order.len() { 0 } else { i + 1 }] }
    /// Position of the first end of a tour edge.
    #[inline(always)] fn left(&self, (x, y): Edge) -> u32 { let p = self.pos[x as usize]; if self.after(p as usize) == y { p } else { self.pos[y as usize] } }
    #[inline(always)] fn has(&self, (x, y): Edge) -> bool { self.after(self.pos[x as usize] as usize) == y || self.after(self.pos[y as usize] as usize) == x }
    fn around(&self, c: u32) -> [u32; 2] { let i = self.pos[c as usize] as usize; [self.order[if i == 0 { self.order.len() - 1 } else { i - 1 }], self.after(i)] }
}

/// What a child changes in its first parent. No edge is in both lists.
struct Child { gain: f64, out: Vec<Edge>, new: Vec<Edge> }

/// How many members have each edge, stored at its smaller city, and the entropy of that.
struct Counts { of: Vec<Vec<(u32, u32)>>, entropy: Vec<f64> }
impl Counts {
    fn new(all: &[Member]) -> Self {
        let p = all.len();
        let mut s = Counts { of: vec![vec![]; all[0].order.len()], entropy: (0..=p + 1).map(|x| { let x = x as f64 / p as f64; if x == 0.0 { 0.0 } else { -x * x.ln() } }).collect() };
        for m in all { for i in 0..m.order.len() { s.add((m.order[i], m.after(i))); } }
        s
    }
    fn get(&self, (x, y): Edge) -> usize { self.of[x.min(y) as usize].iter().find(|e| e.0 == x.max(y)).map_or(0, |e| e.1 as usize) }
    fn add(&mut self, (x, y): Edge) { let r = &mut self.of[x.min(y) as usize]; match r.iter_mut().find(|e| e.0 == x.max(y)) { Some(e) => e.1 += 1, None => r.push((x.max(y), 1)) } }
    fn take(&mut self, (x, y): Edge) { let r = &mut self.of[x.min(y) as usize]; let i = r.iter().position(|e| e.0 == x.max(y)).unwrap(); r[i].1 -= 1; if r[i].1 == 0 { r.swap_remove(i); } }
    /// Gain per entropy that the population loses if the child replaces its first parent. A gain without loss counts most.
    fn value(&self, c: &Child) -> f64 {
        let h = |e: &Edge, by: isize| { let x = self.get(*e); self.entropy[(x as isize + by) as usize] - self.entropy[x] };
        let grows = c.out.iter().map(|e| h(e, -1)).sum::<f64>() + c.new.iter().map(|e| h(e, 1)).sum::<f64>();
        c.gain / (-grows).max(1e-9)
    }
}

/// `--block2 1`: where AB-cycles meet. A block puts some of them into the first parent. Then the edges at some cities come from
/// different parents (C-vertices in the paper), and few of these mean few subtours. An edge that both parents have counts for a cycle
/// at one end of the shared stretch it is in, or its cities would count although it does not matter which parent it is from.
pub struct Contacts {
    /// For each cycle, how many such cities it leaves alone.
    pub alone: Vec<i32>,
    /// For each cycle, the others that it meets and at how many cities. Together, two cycles leave twice that many fewer.
    pub meet: Vec<Vec<(usize, i32)>>,
}
impl Contacts {
    pub fn new(a: &Member, b: &Member, cycles: &[Vec<u32>]) -> Self {
        // The cycles that a city's two edges in `a` belong to.
        let mut of = vec![[NONE; 2]; a.order.len()];
        for (i, c) in cycles.iter().enumerate() { for &x in c { relink(&mut of, x, NONE, i as u32); } }
        for x in 0..of.len() as u32 {
            let [cycle, NONE] = of[x as usize] else { continue };
            if cycle == NONE { continue; }
            // One edge of `x` is shared. The whole stretch of shared edges from here on goes to this cycle.
            let shared = |&y: &u32| b.has((x, y));
            let (mut from, mut at) = (x, *a.around(x).iter().find(|y| shared(y)).unwrap());
            of[x as usize][1] = cycle;
            while of[at as usize][0] == NONE {
                of[at as usize] = [cycle; 2];
                let [l, r] = a.around(at);
                (from, at) = (at, if l == from { r } else { l });
            }
            of[at as usize][1] = cycle;
        }
        let mut s = Contacts { alone: vec![0; cycles.len()], meet: vec![vec![]; cycles.len()] };
        for [i, j] in of {
            if i == j { continue; }
            for (i, j) in [(i as usize, j as usize), (j as usize, i as usize)] {
                s.alone[i] += 1;
                match s.meet[i].iter_mut().find(|m| m.0 == j) { Some(m) => m.1 += 1, None => s.meet[i].push((j, 1)) }
            }
        }
        s
    }
    /// The AB-cycles for a child: `centre` and a random half of the smaller ones that it meets. Then a tabu search adds or drops single
    /// ones, to leave as few cities as it can between edges of different parents, but not 0: that is a copy of the second parent.
    /// Not in the paper, where small instances end up there nearly every time. Returns how many are left, too.
    fn block(&self, cycles: &[Vec<u32>], centre: usize, rng: &mut Rng) -> (i32, Vec<usize>) {
        let (mut used, mut near, mut left) = (vec![false; cycles.len()], vec![0; cycles.len()], 0);
        let change = |used: &[bool], near: &[i32], s: usize| (self.alone[s] - 2 * near[s]) * if used[s] { -1 } else { 1 };
        let turn = |used: &mut Vec<bool>, near: &mut Vec<i32>, left: &mut i32, s: usize| {
            *left += change(used, near, s);
            used[s] = !used[s];
            for &(m, times) in &self.meet[s] { near[m] += if used[s] { times } else { -times }; }
        };
        turn(&mut used, &mut near, &mut left, centre);
        for &(m, _) in &self.meet[centre] { if cycles[m].len() < cycles[centre].len() && rng.below(2) == 0 { turn(&mut used, &mut near, &mut left, m); } }
        let mut best = (if left == 0 { i32::MAX } else { left }, used.clone());
        let (mut free, mut step, mut last) = (vec![0; cycles.len()], 0, 0);
        while step - last < PATIENCE {
            step += 1;
            // A change that has to rest may still lead to the best block so far.
            let options = (0..cycles.len()).filter(|&s| s != centre && (used[s] || near[s] > 0)).map(|s| (change(&used, &near, s), s)).filter(|o| left + o.0 != 0);
            let Some((_, s)) = options.filter(|&(by, s)| free[s] < step || left + by < best.0).min() else { continue };
            turn(&mut used, &mut near, &mut left, s);
            free[s] = step + 1 + rng.below(LONGEST_TENURE);
            if left < best.0 { (best, last) = ((left, used.clone()), step); }
        }
        let set: Vec<usize> = (0..cycles.len()).filter(|&s| best.1[s]).collect();
        // Each city between the parents' edges is counted by its only cycle in the block.
        let counted = set.iter().map(|&i| self.alone[i] - self.meet[i].iter().filter(|m| best.1[m.0]).map(|m| m.1).sum::<i32>()).sum::<i32>();
        debug_assert!(best.0 == counted || best.0 == i32::MAX && counted == 0, "{} cities, but there are {counted}", best.0);
        (counted, set)
    }
}
/// Whether a child of this cost is only a copy of the second parent, judged like the authors' program (GA-EAX, MIT) does: by the
/// cost, and by how many of the edges in which the parents differ it exchanges.
pub fn copies(cost: f64, second: f64, exchanged: usize, differ: usize, eps: f64) -> bool { 2 * exchanged >= differ && (cost - second).abs() <= eps }

/// Scratch space for one pair of parents.
struct Cross<'a, D> {
    d: &'a D, cand: &'a [(f64, u32)], k: usize, eps: f64, check: bool,
    /// `--keepall 1`: merge the subtours of a child even if it gains nothing before that.
    keepall: bool,
    /// Neighbours in the first parent, changed while a child is built and then changed back.
    link: Vec<[u32; 2]>,
    /// Edges of only the first and only the second parent that no AB-cycle has yet.
    rest: [Vec<[u32; 2]>; 2],
    at: Vec<[u32; 2]>, slot: Vec<[u32; 2]>,
    /// The first parent's removed edges by position, and for each stretch behind one the subtour it is in; then per subtour its size and a city.
    cuts: Vec<u32>, sub: Vec<u32>, subtours: Vec<(usize, u32)>,
    children: u64, unmerged: u64,
    /// Children that only gained something through merging, and copies of a second parent.
    late: u64, copies: u64,
}
impl<'a, D: Cost> Cross<'a, D> {
    fn new(d: &'a D, cand: &'a [(f64, u32)], k: usize, eps: f64, check: bool, keepall: bool) -> Self {
        let none = || vec![[NONE; 2]; d.n()];
        Cross { d, cand, k, eps, check, keepall, link: none(), rest: [none(), none()], at: none(), slot: none(), cuts: vec![], sub: vec![], subtours: vec![], children: 0, unmerged: 0, late: 0, copies: 0 }
    }
    /// Splits the edges that only one parent has into AB-cycles: closed walks that take turns between edges of `a` and of `b`.
    /// Each is a list of cities that starts with an edge of `a`.
    fn split(&mut self, a: &Member, b: &Member, rng: &mut Rng) -> Vec<Vec<u32>> {
        let mut open = vec![];
        for (t, (x, y)) in [(a, b), (b, a)].into_iter().enumerate() {
            for i in 0..x.order.len() {
                let e = (x.order[i], x.after(i));
                if y.has(e) { continue; }
                relink(&mut self.rest[t], e.0, NONE, e.1);
                relink(&mut self.rest[t], e.1, NONE, e.0);
                if t == 0 { open.push(e.0); }
            }
        }
        shuffle(&mut open, rng);
        let (mut cycles, mut path) = (vec![], vec![]);
        for s in open { while self.rest[0][s as usize] != [NONE; 2] {
            path.push(s);
            self.at[s as usize][0] = 0;
            // Every city has as many edges of `a` as of `b` left, so the walk only ends where it began.
            while let Some(&v) = path.last() {
                let t = (path.len() - 1) & 1;
                let r = self.rest[t][v as usize];
                let w = r[if r[0] == NONE { 1 } else if r[1] == NONE { 0 } else { rng.below(2) }];
                relink(&mut self.rest[t], v, w, NONE);
                relink(&mut self.rest[t], w, v, NONE);
                let side = path.len() & 1;
                let i = self.at[w as usize][side];
                if i == NONE { self.at[w as usize][side] = path.len() as u32; path.push(w); continue; }
                let mut c = path.split_off(i as usize);
                for (j, &x) in c.iter().enumerate() { self.at[x as usize][(i as usize + j) & 1] = NONE; }
                if side == 1 { c.rotate_left(1); }
                cycles.push(c);
                if i > 0 { self.at[w as usize][side] = i; path.push(w); }
            }
        } }
        cycles
    }

    /// Puts the AB-cycles of `set` into `a`: fills `cuts`, `sub` and `subtours`, and returns how many subtours there are.
    fn exchange(&mut self, a: &Member, cycles: &[Vec<u32>], set: &[usize]) -> usize {
        self.cuts.clear();
        for &s in set { self.cuts.extend(cycles[s].chunks_exact(2).map(|e| a.left((e[0], e[1])))); }
        self.cuts.sort_unstable();
        let k = self.cuts.len();
        // Cut r lies between end 2r and end 2r+1. A city that loses both edges has two ends, and it does not matter which gets what.
        let end = |e: usize, s: &Self| { let p = s.cuts[e / 2] as usize; if e & 1 == 0 { a.order[p] } else { a.after(p) } };
        for e in 0..2 * k { let c = end(e, self); relink(&mut self.slot, c, NONE, e as u32); }
        let mut joined = vec![0; 2 * k];
        for &s in set {
            let c = &cycles[s];
            for i in (1..c.len()).step_by(2) {
                let [x, y] = [c[i], c[(i + 1) % c.len()]].map(|c| { let l = &mut self.slot[c as usize]; let i = (l[0] == NONE) as usize; std::mem::replace(&mut l[i], NONE) as usize });
                (joined[x], joined[y]) = (y, x);
            }
        }
        self.sub.clear();
        self.sub.resize(k, NONE);
        self.subtours.clear();
        for r in 0..k {
            if self.sub[r] != NONE { continue; }
            let (first, mut e, mut size) = (2 * r + 1, 2 * r + 1, 0);
            loop { // stretch r runs from end 2r+1 to end 2r+2
                let (r, to) = if e & 1 == 1 { (e / 2, (e + 1) % (2 * k)) } else { let r = (e / 2 + k - 1) % k; (r, 2 * r + 1) };
                self.sub[r] = self.subtours.len() as u32;
                let (p, q) = (self.cuts[r] as usize, self.cuts[(r + 1) % k] as usize);
                size += if q > p { q - p } else { q + a.order.len() - p };
                e = joined[to];
                if e == first { break; }
            }
            self.subtours.push((size, end(first, self)));
        }
        self.subtours.len()
    }

    /// For each AB-cycle, those that share a city with it.
    fn meeting(&mut self, cycles: &[Vec<u32>]) -> Vec<Vec<usize>> {
        let mut meet = vec![vec![]; cycles.len()];
        for (i, c) in cycles.iter().enumerate() {
            for &x in c {
                let j = std::mem::replace(&mut self.slot[x as usize][0], i as u32);
                if j != NONE && j as usize != i { meet[i].push(j as usize); meet[j as usize].push(i); }
            }
        }
        for &x in cycles.iter().flatten() { self.slot[x as usize][0] = NONE; }
        for m in &mut meet { m.sort_unstable(); m.dedup(); }
        meet
    }
    /// The AB-cycles for a child of the second stage: `centre` and all that meet it. Then a tabu search adds or drops single ones at the
    /// border, to leave as few subtours as it can.
    fn block(&mut self, a: &Member, cycles: &[Vec<u32>], meet: &[Vec<usize>], centre: usize, rng: &mut Rng) -> Vec<usize> {
        let mut set = meet[centre].clone();
        set.push(centre);
        let mut best = (self.exchange(a, cycles, &set), set.clone());
        let mut free = vec![0; cycles.len()];
        for step in 1..=STEPS {
            if best.0 == 1 { break; }
            let mut options: Vec<usize> = set.iter().flat_map(|&s| meet[s].iter().copied().chain([s])).filter(|&s| s != centre && free[s] <= step).collect();
            options.sort_unstable();
            options.dedup();
            shuffle(&mut options, rng);
            options.truncate(OPTIONS);
            let turn = |set: &mut Vec<usize>, s: usize| match set.iter().position(|&x| x == s) { Some(i) => { set.swap_remove(i); } None => set.push(s) };
            let mut next: Option<(usize, usize)> = None;
            for s in options {
                turn(&mut set, s);
                let left = self.exchange(a, cycles, &set);
                turn(&mut set, s);
                if next.is_none_or(|n| left < n.0) { next = Some((left, s)); }
            }
            let Some((left, s)) = next else { break };
            turn(&mut set, s);
            free[s] = step + TENURE;
            if left < best.0 { best = (left, set.clone()); }
        }
        best.1
    }

    /// The first parent with the AB-cycles of `set` exchanged and all subtours merged, if that makes it shorter.
    fn child(&mut self, a: &Member, cycles: &[Vec<u32>], set: &[usize]) -> Option<Child> {
        let mut gain = 0.0;
        let (mut out, mut new) = (vec![], vec![]);
        for &s in set {
            let c = &cycles[s];
            for i in (0..c.len()).step_by(2) {
                let (x, y, z) = (c[i], c[i + 1], c[(i + 2) % c.len()]);
                gain += self.d.d(x, y) - self.d.d(y, z);
                out.push((x, y));
                new.push((y, z));
            }
        }
        // Merging almost never makes a tour shorter. Not in the papers: what gains nothing before a merge is given up.
        let early = gain > self.eps;
        if !early && !self.keepall { return None; }
        self.children += 1;
        let mut left = self.exchange(a, cycles, set);
        if left > 1 {
            rewire(&mut self.link, &out, &new);
            let before = out.len();
            let mut root: Vec<u32> = (0..left as u32).collect();
            let mut open = root.clone();
            while left > 1 && (self.keepall || gain > self.eps) {
                let i = (0..left).min_by_key(|&i| self.subtours[open[i] as usize].0).unwrap();
                let u = open.swap_remove(i);
                let Some((loss, [x, y, v, w])) = self.closest(a, u, &mut root) else { self.unmerged += 1; break };
                gain -= loss;
                out.extend([(x, y), (v, w)]);
                new.extend([(x, v), (y, w)]);
                rewire(&mut self.link, &out[out.len() - 2..], &new[new.len() - 2..]);
                let into = geo::find(&mut root, self.subtour(a, v));
                root[u as usize] = into;
                self.subtours[into as usize].0 += self.subtours[u as usize].0;
                left -= 1;
            }
            // Back to the first parent, in reverse order.
            for i in (before..out.len()).step_by(2).rev() { rewire(&mut self.link, &new[i..i + 2], &out[i..i + 2]); }
            rewire(&mut self.link, &new[..before], &out[..before]);
            if left > 1 || gain <= self.eps { return None; }
            // Merging can remove edges that were just added, and bring back removed ones.
            let key = |&(x, y): &Edge, by: i32| (x.min(y), x.max(y), by);
            let mut all: Vec<_> = out.iter().map(|e| key(e, -1)).chain(new.iter().map(|e| key(e, 1))).collect();
            all.sort_unstable();
            (out, new) = (vec![], vec![]);
            for g in all.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
                match g.iter().map(|e| e.2).sum() { -1 => out.push((g[0].0, g[0].1)), 1 => new.push((g[0].0, g[0].1)), x => assert!(x == 0) }
            }
        }
        if gain <= self.eps { return None; }
        self.late += !early as u64;
        let c = Child { gain, out, new };
        if self.check { let mut m = Member::new(a.cost, a.order.clone()); self.apply(&mut m, &c); rewire(&mut self.link, &c.new, &c.out); }
        Some(c)
    }
    /// The subtour a city was in before any merge.
    #[inline(always)] fn subtour(&self, a: &Member, c: u32) -> u32 { let (k, p) = (self.cuts.len(), a.pos[c as usize]); self.sub[(self.cuts.partition_point(|&x| x < p) + k - 1) % k] }
    /// The cheapest way to join subtour `u` to another one: loss and cities x, y, v, w, for edges xy and vw that become xv and yw.
    /// Only cities near `u` count, as in the papers.
    fn closest(&self, a: &Member, u: u32, root: &mut [u32]) -> Option<(f64, [u32; 4])> {
        let mut best = (f64::INFINITY, [0; 4]);
        let start = self.subtours[u as usize].1;
        let (mut from, mut x) = (self.link[start as usize][0], start);
        loop {
            for &(xv, v) in &self.cand[x as usize * self.k..][..self.k] {
                if xv == f64::INFINITY { break; }
                if geo::find(root, self.subtour(a, v)) == u { continue; }
                for y in self.link[x as usize] { for w in self.link[v as usize] {
                    let loss = xv + self.d.d(y, w) - self.d.d(x, y) - self.d.d(v, w);
                    if loss < best.0 { best = (loss, [x, y, v, w]); }
                } }
            }
            let l = self.link[x as usize];
            (from, x) = (x, if l[0] == from { l[1] } else { l[0] });
            if x == start { return best.0.is_finite().then_some(best); }
        }
    }

    /// Turns a member into the child. `link` must hold its neighbours, and then holds those of the child.
    fn apply(&mut self, m: &mut Member, c: &Child) {
        debug_assert!(c.gain > self.eps, "a child is no shorter than its parent");
        rewire(&mut self.link, &c.out, &c.new);
        let n = m.order.len();
        let (mut from, mut x) = (self.link[0][0], 0);
        for i in 0..n {
            assert!(i == 0 || x != 0, "a child has subtours");
            (m.order[i], m.pos[x as usize]) = (x, i as u32);
            let l = self.link[x as usize];
            (from, x) = (x, if l[0] == from { l[1] } else { l[0] });
        }
        assert!(x == 0, "a child is no tour");
        m.cost -= c.gain;
        if self.check { let real = length(self.d, &m.order); assert!((real - m.cost).abs() <= self.eps + 1e-9 * real.abs(), "cost {} but tour is {real}", m.cost); }
    }
}

/// `--eax 1`: `--pop` tours from our own search, in at most half of the time, then generations of crossover until nothing improves or the time is up.
pub fn run<D: Cost>(d: &D, pts: &[[f64; 2]], cand: &[(f64, u32)], k: usize, c: &Cfg, a: &Args, budget: f64, begin: Instant, rng: &mut Rng) -> Vec<u32> {
    let (n, now) = (d.n(), || begin.elapsed().as_secs_f64());
    let (first, most): (String, _) = (a.get("first", "random".into()), a.get("gens", usize::MAX));
    let (size, kids) = (a.get("pop", population(budget, n, a.get("grow", 0) == 1)), a.get("kids", 30usize));
    let (block2, list) = (a.get("block2", 0) == 1, a.get("list", 0) == 1);
    let mut log = Log { begin, shift: d.shift(), marks: MARKS.into_iter().filter(|&m| m <= budget).collect() };
    // Every tour starts somewhere else, so that the tours differ. The first one starts like the plain search.
    let mut all: Vec<Member> = vec![];
    while all.len() < size && (all.is_empty() || now() < budget / 2.0) {
        let start = match first.as_str() {
            _ if all.is_empty() => geo::greedy(d, Some(pts), cand, k, u32::MAX),
            "random" => { let mut t: Vec<u32> = (0..n as u32).collect(); shuffle(&mut t, rng); t }
            "nearest" => geo::nearest_city(pts, rng),
            _ => panic!("unknown --first"),
        };
        let c = Cfg { maxkicks: 0, ..c.clone() };
        all.push(if list { improved::<D, List>(d, start, cand, k, c, begin, budget, rng) } else { improved::<D, Array>(d, start, cand, k, c, begin, budget, rng) });
        log.marks_until(now(), &all, 0, 0);
    }
    log.line(&all, &format!("start pop={} shared={:.4}", all.len(), shared(&all)), 0, 0);
    let mut cross = Cross::new(d, cand, k, 1e-7 * all[0].cost.abs() / n as f64, c.check, a.get("keepall", 0) == 1);
    let mut counts = Counts::new(&all);
    let (mut stage, mut began) = (1, 0);
    let (mut generation, mut last, mut best) = (0, 0, f64::INFINITY);
    let why = 'all: loop {
        if n < 5 { break "too few cities"; }
        if generation == most { break "--gens"; }
        generation += 1;
        shuffle(&mut all, rng);
        let mut same = true;
        for i in 0..all.len() {
            if now() >= budget { break 'all "time"; }
            log.marks_until(now(), &all, stage, generation);
            let (x, y) = (&all[i], &all[(i + 1) % all.len()]);
            let cycles = cross.split(x, y, rng);
            if cycles.is_empty() { continue; }
            same = false;
            for c in 0..n { cross.link[c] = x.around(c as u32); }
            let mut picks: Vec<usize> = (0..cycles.len()).collect();
            shuffle(&mut picks, rng);
            let mut top: Option<(f64, Child)> = None;
            let contacts = (stage == 2 && block2).then(|| Contacts::new(x, y, &cycles));
            let meet = if stage == 2 && !block2 { cross.meeting(&cycles) } else { vec![] };
            if contacts.is_some() { picks.sort_by_key(|&p| std::cmp::Reverse(cycles[p].len())); }
            for &p in picks.iter().take(kids) {
                let set = match &contacts {
                    Some(m) => {
                        let (left, set) = m.block(&cycles, p, rng);
                        // Every subtour has edges of both parents, so it has at least two cities where they meet.
                        if c.check { assert!(cross.exchange(x, &cycles, &set) <= (left as usize / 2).max(1), "{left} cities between the parents' edges are too few"); }
                        set
                    }
                    None if stage == 2 => cross.block(x, &cycles, &meet, p, rng),
                    None => vec![p],
                };
                if let Some(c) = cross.child(x, &cycles, &set) {
                    if contacts.is_some() && copies(x.cost - c.gain, y.cost, set.iter().map(|&s| cycles[s].len()).sum(), cycles.iter().map(Vec::len).sum(), cross.eps) { cross.copies += 1; continue; }
                    let v = counts.value(&c);
                    if top.as_ref().is_none_or(|t| v > t.0) { top = Some((v, c)); }
                }
            }
            if let Some((_, c)) = top {
                for &e in &c.out { counts.take(e); }
                for &e in &c.new { counts.add(e); }
                cross.apply(&mut all[i], &c);
            }
        }
        if c.check { // the counts still say which edges the members have
            let sorted = |c: &Counts| c.of.iter().map(|r| { let mut r = r.clone(); r.sort_unstable(); r }).collect::<Vec<_>>();
            assert!(sorted(&counts) == sorted(&Counts::new(&all)), "edge counts are wrong");
        }
        let low = best_and_mean(&all).0;
        if low < best - cross.eps { (best, last) = (low, generation); }
        if same { break "all tours are the same"; }
        if generation - last > (1500 / kids).max((generation - began) / 10) {
            if stage == 2 || a.get("stages", 2) == 1 { break "no better tour"; }
            log.line(&all, "switch", stage, generation);
            (stage, began, last) = (2, generation, generation);
        }
    };
    log.marks_until(f64::INFINITY, &all, stage, generation);
    log.line(&all, "end", stage, generation);
    let m = all.iter().min_by(|x, y| x.cost.total_cmp(&y.cost)).unwrap();
    let cost = length(d, &m.order);
    assert!((cost - m.cost).abs() <= 1e-9 * cost.abs().max(1.0), "cost {} but tour is {cost}", m.cost);
    eprintln!("n={n} cost={} wall={:.3} stopped: {why}, pop: {}, children: {}, unmerged: {}, late: {}, copies: {}", cost - d.shift(), now(), all.len(), cross.children, cross.unmerged, cross.late, cross.copies);
    m.order.clone()
}
fn improved<D: Cost, T: Tour>(d: &D, start: Vec<u32>, cand: &[(f64, u32)], k: usize, c: Cfg, begin: Instant, budget: f64, rng: &mut Rng) -> Member {
    let mut s = Search::<D, T>::new(d, start, cand, k, c);
    s.run(begin, budget, rng);
    Member::new(s.cost, s.tour.order())
}
fn best_and_mean(all: &[Member]) -> (f64, f64) { (all.iter().map(|m| m.cost).fold(f64::INFINITY, f64::min), all.iter().map(|m| m.cost).sum::<f64>() / all.len() as f64) }
struct Log { begin: Instant, shift: f64, marks: std::collections::VecDeque<f64> }
impl Log {
    fn line(&self, all: &[Member], name: &str, stage: usize, generation: usize) {
        let (best, mean) = best_and_mean(all);
        eprintln!("eax {name} t={:.3} stage={stage} gen={generation} best={} avg={:.1}", self.begin.elapsed().as_secs_f64(), best - self.shift, mean - self.shift);
    }
    fn marks_until(&mut self, t: f64, all: &[Member], stage: usize, generation: usize) {
        while self.marks.front().is_some_and(|&m| t >= m) { let m = self.marks.pop_front().unwrap(); self.line(all, &format!("mark={m}"), stage, generation); }
    }
}
/// Seconds at which the state is printed, so that one long run also answers for shorter ones.
const MARKS: [f64; 12] = [1.0, 2.0, 5.0, 10.0, 20.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1200.0, 3600.0];

/// How many tours can converge in time: in trial runs with 3,000 and 10,000 cities that took 30 to 40 microseconds per tour and city (generated, uniform).
/// `--grow 1`: above 10,000 cities, that time grows with the size, as in the papers.
pub fn population(budget: f64, n: usize, grow: bool) -> usize {
    let each = if grow { 50.0 * (n as f64 / 10000.0).max(1.0) } else { 50.0 };
    (budget * 1e6 / (each * n as f64)).round().clamp(20.0, 300.0) as usize
}

/// Share of its edges that a tour has in common with the next one, on average.
pub fn shared(all: &[Member]) -> f64 {
    let n = all[0].order.len();
    let both = |x: &Member, y: &Member| (0..n).filter(|&i| y.has((x.order[i], x.after(i)))).count();
    (0..all.len()).map(|i| both(&all[i], &all[(i + 1) % all.len()])).sum::<usize>() as f64 / (n * all.len()) as f64
}

/// Removes the edges `out` and adds the edges `new`.
fn rewire(link: &mut [[u32; 2]], out: &[Edge], new: &[Edge]) {
    for &(x, y) in out { relink(link, x, y, NONE); relink(link, y, x, NONE); }
    for &(x, y) in new { relink(link, x, NONE, y); relink(link, y, NONE, x); }
}

/// In the neighbours of `x`, puts `to` in the place of `from`.
#[inline(always)] fn relink(link: &mut [[u32; 2]], x: u32, from: u32, to: u32) {
    let l = &mut link[x as usize];
    let i = (l[0] != from) as usize;
    debug_assert_eq!(l[i], from);
    l[i] = to;
}
fn shuffle<T>(v: &mut [T], rng: &mut Rng) { for i in (1..v.len()).rev() { v.swap(i, rng.below(i + 1)); } }
