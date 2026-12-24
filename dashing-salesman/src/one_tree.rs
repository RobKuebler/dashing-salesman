//! 1-trees, the lower bound of the exact solve: a cheapest spanning tree of all cities but one, and the
//! two cheapest edges of that one. Every tour is such a tree too, so none is cheaper.

use crate::lower_bound::rounding_margin;

/// Stands for no edge and no city.
const NONE: u32 = u32::MAX;

/// An edge that a better tour may contain, or has to.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    /// Its place in the list of the root.
    pub(crate) number: u32,
    pub(crate) ends: [u32; 2],
    /// Without prices.
    pub(crate) cost: f64,
    pub(crate) required: bool,
    /// How many of the last 1-trees contained it.
    pub(crate) seen: u32,
    /// How much the bound rises without this edge, by the last [`OneTree::settle`]. Negative if the
    /// 1-tree did not contain it.
    pub(crate) detour: f64,
}

/// The last 1-tree, and the memory to build the next one.
pub(crate) struct OneTree {
    cities: usize,
    /// Where the edges at each city begin in `around`, and where they end at last.
    first: Vec<u32>,
    /// The other city, and the place in the list of edges.
    around: Vec<[u32; 2]>,
    /// The cost with prices of each edge.
    keys: Vec<f64>,
    /// The cities in the order in which the spanning tree took them in.
    order: Vec<u32>,
    /// For each city, the one that it was joined to, and the edge between them.
    up: Vec<u32>,
    via: Vec<u32>,
    lowest: Vec<f64>,
    waiting: Vec<u32>,
    pub(crate) degrees: Vec<u32>,
    left_out: usize,
    /// The two edges of the city that is left out, the cheaper one first. That one is in the spanning
    /// tree too, where the city is a leaf.
    closing: [u32; 2],
}

impl OneTree {
    pub(crate) fn new(cities: usize) -> Self {
        Self {
            cities,
            first: Vec::new(),
            around: Vec::new(),
            keys: Vec::new(),
            order: Vec::new(),
            up: vec![NONE; cities],
            via: vec![NONE; cities],
            lowest: vec![0.0; cities],
            waiting: Vec::new(),
            degrees: vec![0; cities],
            left_out: 0,
            closing: [NONE; 2],
        }
    }

    pub(crate) fn cities(&self) -> usize {
        self.cities
    }

    /// Has to come before everything else whenever edges were added or removed.
    pub(crate) fn load(&mut self, edges: &[Edge]) {
        self.first.clear();
        self.first.resize(self.cities + 2, 0);
        for end in edges.iter().flat_map(|edge| edge.ends) {
            self.first[end as usize + 2] += 1;
        }
        for city in 2..self.first.len() {
            self.first[city] += self.first[city - 1];
        }
        self.around.resize(2 * edges.len(), [NONE; 2]);
        for (place, &Edge { ends: [a, b], .. }) in edges.iter().enumerate() {
            for (city, other) in [(a, b), (b, a)] {
                let free = &mut self.first[city as usize + 1];
                self.around[*free as usize] = [other, place as u32];
                *free += 1;
            }
        }
    }

    fn around(&self, city: usize) -> &[[u32; 2]] {
        &self.around[self.first[city] as usize..self.first[city + 1] as usize]
    }

    /// Builds the cheapest 1-tree that contains all required edges, and returns what no tour of these
    /// edges can beat. Returns `None` if they allow no tour.
    ///
    /// There must be at most two required edges at a city, and they must not close a cycle, except for a
    /// whole tour if there are no other edges left.
    ///
    /// Which city is left out makes a difference. This tries all leaves of the spanning tree of all
    /// cities: without a leaf, the rest is a cheapest spanning tree of the other cities. Its edge there
    /// is the cheapest one at that city, or a required one, and any second required one would be in the
    /// tree as well.
    ///
    /// The bound is safe for the reasons at [`Check::close`](crate::lower_bound::Check::close): the
    /// tree is the cheapest under exactly the rounded keys, only among those with all required edges.
    pub(crate) fn build(&mut self, edges: &[Edge], prices: &[f64]) -> Option<f64> {
        self.keys.clear();
        self.keys.extend(edges.iter().map(|edge| {
            let [a, b] = edge.ends.map(|city| prices[city as usize]);
            edge.cost + (a + b)
        }));
        self.join_all(edges);
        if self.order.len() < self.cities {
            return None;
        }

        self.degrees.fill(0);
        for city in &self.order[1..] {
            for end in edges[self.via[*city as usize] as usize].ends {
                self.degrees[end as usize] += 1;
            }
        }
        let mut dearest = f64::NEG_INFINITY;
        self.closing = [NONE; 2];
        for (city, &degree) in self.degrees.iter().enumerate() {
            if degree != 1 {
                continue;
            }
            // The first city was not joined to another one, but the second one to it.
            let joined = if city == 0 {
                self.order[1]
            } else {
                city as u32
            };
            let in_tree = self.via[joined as usize];
            let key = |edge: u32| self.keys[edge as usize];
            let others = self.around(city).iter().map(|&[_, edge]| edge);
            let others = others.filter(|&edge| edge != in_tree);
            let second = others.min_by(|&a, &b| key(a).total_cmp(&key(b)))?;
            if self.closing[0] == NONE || key(second) > dearest {
                dearest = key(second);
                (self.left_out, self.closing) = (city, [in_tree, second]);
            }
        }
        for end in edges[self.closing[1] as usize].ends {
            self.degrees[end as usize] += 1;
        }

        let cost: f64 = self.chosen().map(|edge| edges[edge as usize].cost).sum();
        let (mut value, mut size) = (cost, cost);
        for (price, &degree) in prices.iter().zip(&self.degrees) {
            let degree = f64::from(degree);
            value += price * (degree - 2.0);
            size += price.abs() * (degree + 2.0);
        }
        let bound = value - rounding_margin(self.cities) * size;
        Some(if bound.is_finite() {
            bound
        } else {
            f64::NEG_INFINITY
        })
    }

    /// Prim's method, beginning at city 0. Required edges come before all others.
    // shortcut: looks at all waiting cities in every step, use a heap if lists for more than about
    // 1,000 cities ever get short enough to come here.
    fn join_all(&mut self, edges: &[Edge]) {
        self.order.clear();
        self.waiting.clear();
        self.via.fill(NONE);
        self.up.fill(NONE);
        // Marks cities that are in the tree, so that no edge can improve on it.
        const JOINED: f64 = f64::NEG_INFINITY;
        const REQUIRED: f64 = f64::MIN;
        let mut city = 0;
        loop {
            self.order.push(city as u32);
            self.lowest[city] = JOINED;
            let places = self.first[city] as usize..self.first[city + 1] as usize;
            for &[other, edge] in &self.around[places] {
                let (to, edge_place) = (other as usize, edge as usize);
                let key = if edges[edge_place].required {
                    REQUIRED
                } else {
                    self.keys[edge_place]
                };
                if other != 0 && self.via[to] == NONE {
                    self.waiting.push(other);
                } else if key >= self.lowest[to] {
                    continue;
                }
                self.lowest[to] = key;
                self.up[to] = city as u32;
                self.via[to] = edge;
            }
            let Some(&first) = self.waiting.first() else {
                return;
            };
            let (mut nearest, mut lowest) = (0, self.lowest[first as usize]);
            for (place, &other) in self.waiting.iter().enumerate() {
                if self.lowest[other as usize] < lowest {
                    (nearest, lowest) = (place, self.lowest[other as usize]);
                }
            }
            city = self.waiting.swap_remove(nearest) as usize;
        }
    }

    /// The edges of the 1-tree.
    pub(crate) fn chosen(&self) -> impl Iterator<Item = u32> {
        let joined = self.order[1..].iter();
        let joined = joined.map(|&city| self.via[city as usize]);
        joined.chain([self.closing[1]])
    }

    /// The order of the cities if the 1-tree is a tour.
    pub(crate) fn tour(&self, edges: &[Edge]) -> Option<Vec<usize>> {
        if self.degrees.iter().any(|&degree| degree != 2) {
            return None;
        }
        let mut next = vec![[NONE; 2]; self.cities];
        for edge in self.chosen() {
            let [a, b] = edges[edge as usize].ends;
            for (city, other) in [(a, b), (b, a)] {
                let next = &mut next[city as usize];
                next[usize::from(next[0] != NONE)] = other;
            }
        }
        let (mut last, mut city) = (NONE, 0);
        let order = (0..self.cities).map(|_| {
            let [a, b] = next[city as usize];
            let after = if a == last { b } else { a };
            last = std::mem::replace(&mut city, after);
            last as usize
        });
        Some(order.collect())
    }

    /// Removes the edges that no better tour contains, requires those that every better tour contains,
    /// and returns how many of both there were. Rates the edges of the 1-tree by their
    /// [`detour`](Edge::detour). Has to come right after [`build`](Self::build).
    ///
    /// If an edge replaces another one in the 1-tree, the bound changes by the difference between their
    /// keys. `limit` says for the key of the edge that goes from which key on that rules out every
    /// better tour, and allows for rounding errors.
    pub(crate) fn settle(&self, edges: &mut Vec<Edge>, limit: impl Fn(f64) -> f64) -> usize {
        let key = |edge: u32| self.keys[edge as usize];
        let mut depths = vec![0u32; self.cities];
        for &city in &self.order[1..] {
            depths[city as usize] = depths[self.up[city as usize] as usize] + 1;
        }
        let mut chosen = vec![false; edges.len()];
        self.chosen().for_each(|edge| chosen[edge as usize] = true);
        let mut excluded = vec![false; edges.len()];
        // The cheapest edge that could replace the one above each city, and either edge of the city
        // that is left out.
        let mut instead = vec![f64::INFINITY; self.cities];
        let mut third = f64::INFINITY;
        let mut way = Vec::new();
        for place in (0..edges.len() as u32).filter(|&edge| !chosen[edge as usize]) {
            let [mut a, mut b] = edges[place as usize].ends;
            if [a, b].contains(&(self.left_out as u32)) {
                // It would replace the dearer one of the two edges there. That one is never required.
                if key(place) > limit(key(self.closing[1])) {
                    excluded[place as usize] = true;
                } else {
                    third = third.min(key(place));
                }
                continue;
            }
            // It would replace the dearest edge on the way between its ends that is not required. The
            // city that is left out is a leaf, so no way leads through it.
            let mut dearest = f64::NEG_INFINITY;
            way.clear();
            while a != b {
                if depths[a as usize] < depths[b as usize] {
                    (a, b) = (b, a);
                }
                way.push(a);
                let above = self.via[a as usize];
                if !edges[above as usize].required {
                    dearest = dearest.max(key(above));
                }
                a = self.up[a as usize];
            }
            if key(place) > limit(dearest) {
                excluded[place as usize] = true;
                continue;
            }
            for &city in &way {
                instead[city as usize] = instead[city as usize].min(key(place));
            }
        }

        let mut changed = 0;
        for edge in edges.iter_mut() {
            edge.detour = f64::NEG_INFINITY;
        }
        let mut rate = |place: u32, instead: f64| {
            let edge = &mut edges[place as usize];
            edge.detour = instead - key(place);
            if !edge.required && instead > limit(key(place)) {
                edge.required = true;
                changed += 1;
            }
        };
        for &city in &self.order[1..] {
            let place = self.via[city as usize];
            if place != self.closing[0] {
                rate(place, instead[city as usize]);
            }
        }
        self.closing.iter().for_each(|&place| rate(place, third));

        let before = edges.len();
        let mut excluded = excluded.into_iter();
        edges.retain(|_| !excluded.next().expect("there is one for each edge"));
        changed + before - edges.len()
    }
}
