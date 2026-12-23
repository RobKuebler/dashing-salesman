//! Tour structures behind one seam (ticket 09): order keys, neighbours, and a whole k-exchange at once with undo.
use crate::search::KM;

/// An edge of rank r (in tour order) has left end 2r and right end 2r+1; `ends` maps ends to cities, `adj` ends to the ends
/// they get joined to, `keys` holds the sorted keys of the left ends. Segment i runs from end 2i+1 to end 2i+2.
pub trait Tour {
    fn new(tour: Vec<u32>, short: usize, origin: bool) -> Self;
    fn key(&self, c: u32) -> u32;
    fn at(&self, key: usize) -> u32;
    fn next(&self, c: u32) -> u32;
    fn prev(&self, c: u32) -> u32;
    /// Returns how many cities changed place.
    fn apply(&mut self, k: usize, ends: &[u32; 2 * KM], keys: &[u32; KM], adj: &[u8; 2 * KM]) -> usize;
    fn undo(&mut self) -> usize;
    /// Where the last rewrite began and how many cities it covered.
    fn span(&self) -> (usize, usize) { unimplemented!() }
    /// Moves that can still be undone.
    fn mark(&self) -> usize;
    fn forget(&mut self);
    fn order(&self) -> Vec<u32>;
}
/// The segment that stays in place, and the length of all the others.
#[inline(always)] fn longest(n: usize, k: usize, keys: &[u32; KM]) -> (usize, usize) {
    let m = (0..k).max_by_key(|&i| seg(n, k, keys, i)).unwrap();
    (m, n - seg(n, k, keys, m))
}
#[inline(always)] fn seg(n: usize, k: usize, keys: &[u32; KM], i: usize) -> usize {
    let (a, b) = (keys[i] as usize, keys[if i + 1 == k { 0 } else { i + 1 }] as usize);
    if b > a { b - a } else { b + n - a }
}

pub struct Array { n: usize, tour: Vec<u32>, pos: Vec<u32>, log: Vec<u32>, moves: Vec<(u32, u32)>, buf: Vec<u32> }
impl Array {
    fn put(tour: &mut [u32], pos: &mut [u32], from: usize, src: &[u32]) {
        let (a, b) = src.split_at(src.len().min(tour.len() - from));
        for (from, part) in [(from, a), (0, b)] {
            tour[from..from + part.len()].copy_from_slice(part);
            // SAFETY: tours hold cities below n only.
            for (x, &c) in part.iter().enumerate() { unsafe { *pos.get_unchecked_mut(c as usize) = (from + x) as u32; } }
        }
    }
}
impl Tour for Array {
    fn new(tour: Vec<u32>, _: usize, _: bool) -> Self {
        let mut pos = vec![0; tour.len()];
        for (i, &c) in tour.iter().enumerate() { pos[c as usize] = i as u32; }
        Array { n: tour.len(), tour, pos, log: vec![], moves: vec![], buf: vec![] }
    }
    // SAFETY of the unchecked reads: `tour` and `pos` are permutations of 0..n.
    #[inline(always)] fn key(&self, c: u32) -> u32 { unsafe { *self.pos.get_unchecked(c as usize) } }
    #[inline(always)] fn at(&self, i: usize) -> u32 { unsafe { *self.tour.get_unchecked(i) } }
    #[inline(always)] fn next(&self, c: u32) -> u32 { let i = self.key(c) as usize + 1; self.at(if i == self.n { 0 } else { i }) }
    #[inline(always)] fn prev(&self, c: u32) -> u32 { let i = self.key(c) as usize; self.at(if i == 0 { self.n - 1 } else { i - 1 }) }
    fn apply(&mut self, k: usize, _: &[u32; 2 * KM], keys: &[u32; KM], adj: &[u8; 2 * KM]) -> usize {
        let n = self.n;
        let (m, len) = longest(n, k, keys);
        self.buf.clear();
        let mut e = adj[2 * ((m + 1) % k)] as usize;
        while e != 2 * m + 1 {
            let i = if e & 1 == 1 { e / 2 } else { (e / 2 + k - 1) % k };
            let (a, l) = (keys[i] as usize + 1, seg(n, k, keys, i));
            // positions a..a+l, split where they wrap around
            let (x, y) = (&self.tour[a.min(n)..(a + l).min(n)], &self.tour[a.max(n) - n..(a + l).max(n) - n]);
            if e & 1 == 1 { self.buf.extend_from_slice(x); self.buf.extend_from_slice(y); e = 2 * ((i + 1) % k); }
            else { self.buf.extend(y.iter().rev()); self.buf.extend(x.iter().rev()); e = 2 * i + 1; }
            e = adj[e] as usize;
        }
        debug_assert_eq!(self.buf.len(), len);
        let from = (keys[(m + 1) % k] as usize + 1) % n;
        self.moves.push((from as u32, len as u32));
        let first = len.min(n - from);
        self.log.extend_from_slice(&self.tour[from..from + first]);
        self.log.extend_from_slice(&self.tour[..len - first]);
        Self::put(&mut self.tour, &mut self.pos, from, &self.buf);
        len
    }
    fn undo(&mut self) -> usize {
        let (from, len) = self.moves.pop().unwrap();
        let at = self.log.len() - len as usize;
        Self::put(&mut self.tour, &mut self.pos, from as usize, &self.log[at..]);
        self.log.truncate(at);
        len as usize
    }
    fn span(&self) -> (usize, usize) { let m = self.moves.last().unwrap(); (m.0 as usize, m.1 as usize) }
    fn mark(&self) -> usize { self.moves.len() }
    fn forget(&mut self) { self.log.clear(); self.moves.clear(); }
    fn order(&self) -> Vec<u32> { self.tour.clone() }
}

/// Block size as a power of two, set when building: BLOCK=9 cargo build --release
const S: u32 = match option_env!("BLOCK") { Some(b) => { let b = b.as_bytes(); let mut x = 0; let mut i = 0; while i < b.len() { x = x * 10 + (b[i] - b'0') as u32; i += 1; } x } None => 9 };
const CAP: usize = 1 << S;

/// Cities of a block lie in slots lo..hi, backwards if `flip` is all ones. key = base + (slot ^ flip).
#[derive(Clone, Copy, Default)]
struct Block { lo: u32, hi: u32, base: u32, flip: u32, rank: u32 }
impl Block { #[inline(always)] fn size(&self) -> usize { (self.hi - self.lo) as usize } }

/// Two-level list: blocks of up to CAP cities, each stored contiguously and read in either direction. Neighbouring blocks hold
/// more than CAP cities together, so there are at most about 2n/CAP. Moves of up to `short` cities rewrite slots in place;
/// longer ones cut blocks and rearrange them.
pub struct List {
    n: usize, short: usize, origin: bool, pos: Vec<u32>, seq: Vec<u32>, blocks: Vec<Block>, order: Vec<u32>, new: Vec<u32>, free: Vec<u32>,
    buf: Vec<u32>, log: Vec<Undo>,
}
#[derive(Clone, Copy)]
struct Undo { k: u8, m: u8, ends: [u32; UE], adj: [u8; UE] }
/// Edge ends an undo record holds: enough for the real search, or for the self-test's deeper ones when blocks are tiny.
const UE: usize = if S < 5 { 2 * KM } else { 8 };

impl List {
    #[inline(always)] fn block(&self, c: u32) -> (u32, &Block) { unsafe { let s = *self.pos.get_unchecked(c as usize); (s, self.blocks.get_unchecked((s >> S) as usize)) } }
    #[inline(always)] fn id(&self, c: u32) -> u32 { self.pos[c as usize] >> S }
    #[cold] #[inline(never)] fn over(&self, rank: u32, fwd: bool) -> u32 {
        let r = rank as usize;
        let l = self.order.len();
        let b = &self.blocks[self.order[if fwd { if r + 1 == l { 0 } else { r + 1 } } else if r == 0 { l - 1 } else { r - 1 }] as usize];
        self.seq[if fwd == (b.flip == 0) { b.lo } else { b.hi - 1 } as usize]
    }
    /// The slots of `len` cities from city `c` on, block by block: (lowest slot, highest slot + 1, read upwards?).
    #[inline(always)] fn runs(&self, c: u32, mut len: usize, fwd: bool, mut f: impl FnMut(usize, usize, bool)) {
        let (mut s, b) = self.block(c);
        let (mut b, l) = (*b, self.order.len());
        loop {
            let up = fwd == (b.flip == 0);
            let take = len.min(if up { b.hi - s } else { s + 1 - b.lo } as usize);
            if up { f(s as usize, s as usize + take, true) } else { f(s as usize + 1 - take, s as usize + 1, false) }
            len -= take;
            if len == 0 { return; }
            let r = b.rank as usize;
            b = self.blocks[self.order[if fwd { if r + 1 == l { 0 } else { r + 1 } } else if r == 0 { l - 1 } else { r - 1 }] as usize];
            s = if fwd == (b.flip == 0) { b.lo } else { b.hi - 1 };
        }
    }
    /// Copy slots a..b to `to`, which may overlap.
    fn shift(&mut self, a: usize, b: usize, to: usize) {
        self.seq.copy_within(a..b, to);
        for x in to..to + b - a { self.pos[self.seq[x] as usize] = x as u32; }
    }
    /// Cut block `id` so that slot `x` starts the upper part. The smaller part moves to a fresh block. Returns the two in tour order.
    fn split(&mut self, id: u32, x: u32) -> (u32, u32) {
        let new = self.free.pop().unwrap();
        let b = self.blocks[id as usize];
        let up = b.hi - x <= x - b.lo;
        let (a, z) = if up { (x, b.hi) } else { (b.lo, x) };
        let lo = ((new as usize) << S) + (CAP - (z - a) as usize) / 2;
        self.shift(a as usize, z as usize, lo);
        self.blocks[new as usize] = Block { lo: lo as u32, hi: lo as u32 + z - a, ..b };
        if up { self.blocks[id as usize].hi = x } else { self.blocks[id as usize].lo = x }
        if up == (b.flip == 0) { (id, new) } else { (new, id) }
    }
    /// Join two blocks that follow each other in the tour. The smaller one moves.
    fn merge(&mut self, a: u32, b: u32) -> u32 {
        let (stay, go, after) = if self.blocks[a as usize].size() >= self.blocks[b as usize].size() { (a, b, true) } else { (b, a, false) };
        let (mut s, g) = (self.blocks[stay as usize], self.blocks[go as usize]);
        let top = after == (s.flip == 0); // the slots above, or those below
        let (first, l) = ((stay as usize) << S, g.size());
        if if top { s.hi as usize + l > first + CAP } else { (s.lo as usize) < first + l } {
            let lo = if top { first } else { first + CAP - s.size() };
            self.shift(s.lo as usize, s.hi as usize, lo);
            (s.hi, s.lo) = ((lo + s.size()) as u32, lo as u32);
        }
        let to = if top { s.hi as usize } else { s.lo as usize - l };
        for i in 0..l {
            let c = self.seq[if s.flip == g.flip { g.lo as usize + i } else { g.hi as usize - 1 - i }];
            self.seq[to + i] = c;
            self.pos[c as usize] = (to + i) as u32;
        }
        if top { s.hi += l as u32 } else { s.lo -= l as u32 }
        self.blocks[stay as usize] = s;
        self.free.push(go);
        stay
    }
    /// Make `new` the order of the blocks: merge small neighbours, then number everything.
    fn renumber(&mut self) {
        self.order.clear();
        for i in 0..self.new.len() {
            let x = self.new[i];
            match self.order.last() {
                Some(&l) if self.blocks[l as usize].size() + self.blocks[x as usize].size() <= CAP => { let j = self.merge(l, x); *self.order.last_mut().unwrap() = j; }
                _ => self.order.push(x),
            }
        }
        let mut start = 0u32;
        for (r, &x) in self.order.iter().enumerate() {
            let b = &mut self.blocks[x as usize];
            b.rank = r as u32;
            b.base = if b.flip == 0 { start.wrapping_sub(b.lo) } else { start.wrapping_add(b.hi) };
            start = start.wrapping_add(b.hi - b.lo);
        }
        debug_assert_eq!(start as usize, self.n);
    }
    fn exchange(&mut self, k: usize, ends: &[u32], keys: &[u32; KM], adj: &[u8], m: usize) {
        let n = self.n;
        let len = n - seg(n, k, keys, m);
        let mut e = adj[2 * ((m + 1) % k)] as usize;
        if len <= self.short {
            let mut buf = std::mem::take(&mut self.buf);
            buf.clear();
            while e != 2 * m + 1 {
                let fwd = e & 1 == 1;
                let i = if fwd { e / 2 } else { (e / 2 + k - 1) % k };
                self.runs(ends[e], seg(n, k, keys, i), fwd, |a, b, up| if up { buf.extend_from_slice(&self.seq[a..b]) } else { buf.extend(self.seq[a..b].iter().rev()) });
                e = adj[if fwd { 2 * ((i + 1) % k) } else { 2 * i + 1 }] as usize;
            }
            // the borrow of `self` in `runs` rules out writing through it; at most a few runs, so collect them first
            let (mut at, mut spans) = (0, std::mem::take(&mut self.new));
            spans.clear();
            self.runs(ends[2 * ((m + 1) % k) + 1], len, true, |a, b, up| spans.extend([a as u32, b as u32, up as u32]));
            for s in spans.chunks_exact(3) {
                let (a, b) = (s[0] as usize, s[1] as usize);
                let src = &buf[at..at + b - a];
                let dst = &mut self.seq[a..b];
                // SAFETY: `buf` holds cities below n only.
                if s[2] == 1 { dst.copy_from_slice(src); for (x, &c) in src.iter().enumerate() { unsafe { *self.pos.get_unchecked_mut(c as usize) = (a + x) as u32; } } }
                else { for (x, &c) in src.iter().enumerate() { dst[b - a - 1 - x] = c; unsafe { *self.pos.get_unchecked_mut(c as usize) = (b - 1 - x) as u32; } } }
                at += b - a;
            }
            (self.buf, self.new) = (buf, spans);
            return;
        }
        // Cut the blocks at the removed edges, last one first so that the ranks below stay right.
        for r in (0..k).rev() {
            let (a, b) = (self.pos[ends[2 * r] as usize], self.pos[ends[2 * r + 1] as usize]);
            if a >> S != b >> S || keys[r] as usize == n - 1 { continue; }
            let rank = self.blocks[(a >> S) as usize].rank as usize;
            let (x, y) = self.split(a >> S, a.max(b));
            self.order[rank] = x;
            self.order.insert(rank + 1, y);
        }
        for (r, &x) in self.order.iter().enumerate() { self.blocks[x as usize].rank = r as u32; }
        self.new.clear();
        let (mut e, l) = (2 * m + 1, self.order.len());
        loop {
            let fwd = e & 1 == 1;
            let i = if fwd { e / 2 } else { (e / 2 + k - 1) % k };
            let out = if fwd { 2 * ((i + 1) % k) } else { 2 * i + 1 };
            let (mut r, last) = (self.blocks[self.id(ends[e]) as usize].rank as usize, self.id(ends[out]));
            loop {
                let x = self.order[r];
                self.new.push(x);
                if !fwd { self.blocks[x as usize].flip ^= u32::MAX; }
                if x == last { break; }
                r = if fwd { if r + 1 == l { 0 } else { r + 1 } } else if r == 0 { l - 1 } else { r - 1 };
            }
            e = adj[out] as usize;
            if e == 2 * m + 1 { break; }
        }
        if self.origin { // position 0 stays where the array would have it, so both follow the same search path
            let (mut left, mut i) = (n - (keys[m] as usize + 1) % n, 0);
            while left >= self.blocks[self.new[i] as usize].size() { left -= self.blocks[self.new[i] as usize].size(); i += 1; if i == self.new.len() { break; } }
            if left > 0 {
                let b = self.blocks[self.new[i] as usize];
                let (x, y) = self.split(self.new[i], if b.flip == 0 { b.lo + left as u32 } else { b.hi - left as u32 });
                self.new[i] = x;
                i += 1;
                self.new.insert(i, y);
            }
            let l = self.new.len();
            self.new.rotate_left(i % l);
        }
        self.renumber();
    }
}
impl Tour for List {
    fn new(tour: Vec<u32>, short: usize, origin: bool) -> Self {
        let n = tour.len();
        let fill = (CAP * 3 / 4).max(1);
        let slots = 2 * n / CAP + 2 + n.div_ceil(fill) + 2 * KM;
        let mut t = List { n, short, origin, pos: vec![0; n], seq: vec![0; slots << S], blocks: vec![Block::default(); slots], order: vec![], new: vec![], free: vec![], buf: vec![], log: vec![] };
        for (i, part) in tour.chunks(fill).enumerate() {
            let lo = (i << S) + (CAP - part.len()) / 2;
            for (x, &c) in part.iter().enumerate() { t.seq[lo + x] = c; t.pos[c as usize] = (lo + x) as u32; }
            t.blocks[i] = Block { lo: lo as u32, hi: (lo + part.len()) as u32, ..Block::default() };
            t.new.push(i as u32);
        }
        t.free = (t.new.len() as u32..slots as u32).rev().collect();
        t.renumber();
        t
    }
    #[inline(always)] fn key(&self, c: u32) -> u32 { let (s, b) = self.block(c); b.base.wrapping_add(s ^ b.flip) }
    fn at(&self, key: usize) -> u32 {
        let first = |x: u32| { let b = &self.blocks[x as usize]; if b.flip == 0 { b.base.wrapping_add(b.lo) } else { b.base.wrapping_sub(b.hi) } };
        let x = self.order[self.order.partition_point(|&x| first(x) as usize <= key) - 1];
        let (b, off) = (&self.blocks[x as usize], key as u32 - first(x));
        self.seq[if b.flip == 0 { b.lo + off } else { b.hi - 1 - off } as usize]
    }
    #[inline(always)] fn next(&self, c: u32) -> u32 {
        let (s, b) = self.block(c);
        let (edge, to) = if b.flip == 0 { (b.hi - 1, s + 1) } else { (b.lo, s.wrapping_sub(1)) };
        if s == edge { self.over(b.rank, true) } else { unsafe { *self.seq.get_unchecked(to as usize) } }
    }
    #[inline(always)] fn prev(&self, c: u32) -> u32 {
        let (s, b) = self.block(c);
        let (edge, to) = if b.flip == 0 { (b.lo, s.wrapping_sub(1)) } else { (b.hi - 1, s + 1) };
        if s == edge { self.over(b.rank, false) } else { unsafe { *self.seq.get_unchecked(to as usize) } }
    }
    fn apply(&mut self, k: usize, ends: &[u32; 2 * KM], keys: &[u32; KM], adj: &[u8; 2 * KM]) -> usize {
        assert!(2 * k <= UE, "undo record too small");
        let (m, len) = longest(self.n, k, keys);
        self.exchange(k, ends, keys, adj, m);
        self.log.push(Undo { k: k as u8, m: m as u8, ends: ends[..UE].try_into().unwrap(), adj: adj[..UE].try_into().unwrap() });
        len
    }
    /// The inverse exchange: cut the new edges, join the old ones.
    fn undo(&mut self) -> usize {
        let u = self.log.pop().unwrap();
        let k = u.k as usize;
        let mut cut = [(0u32, 0u8); UE / 2]; // key and old number of every left end
        let mut j = 0;
        for e in 0..2 * k as u8 {
            let f = u.adj[e as usize];
            if e > f { continue; }
            let (a, b) = (u.ends[e as usize], u.ends[f as usize]);
            let l = if self.next(a) == b { e } else { f };
            cut[j] = (self.key(u.ends[l as usize]), l);
            j += 1;
        }
        cut[..k].sort_unstable();
        let (mut keys, mut ends, mut num, mut adj) = ([0; KM], [0; UE], [0u8; UE], [0u8; UE]);
        for r in 0..k {
            let l = cut[r].1 as usize;
            let g = u.adj[l] as usize;
            keys[r] = cut[r].0;
            (ends[2 * r], ends[2 * r + 1]) = (u.ends[l], u.ends[g]);
            (num[l], num[g]) = (2 * r as u8, 2 * r as u8 + 1);
        }
        for e in 0..2 * k { adj[num[e] as usize] = num[e ^ 1]; }
        // The segment that stayed in place then stays in place again, so the direction of travel comes back too.
        let m = num[2 * u.m as usize + 1] as usize / 2;
        self.exchange(k, &ends, &keys, &adj, m);
        self.n - seg(self.n, k, &keys, m)
    }
    fn mark(&self) -> usize { self.log.len() }
    fn forget(&mut self) { self.log.clear(); }
    fn order(&self) -> Vec<u32> {
        let mut t = Vec::with_capacity(self.n);
        for &x in &self.order { let b = &self.blocks[x as usize]; let s = &self.seq[b.lo as usize..b.hi as usize]; if b.flip == 0 { t.extend_from_slice(s) } else { t.extend(s.iter().rev()) } }
        t
    }
}
