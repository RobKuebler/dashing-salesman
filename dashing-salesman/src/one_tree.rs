//! 1-trees, the lower bound of the exact solve: a cheapest spanning tree of all cities but one, and the
//! two cheapest edges of that one. Every tour is such a tree too, so none is cheaper.
//!
//! In asymmetric instances, the edges are arcs. The spanning tree takes them whichever way they lead, but
//! the city that is left out gets one arc that leaves it and one that enters it, from another city.

use crate::lower_bound::rounding_margin;

/// Stands for no edge and no city.
const NONE: u32 = u32::MAX;

/// An edge that a better tour may contain, or has to. In asymmetric instances, it leads from the first
/// of its ends to the second, and the way back is an edge of its own.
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
///
/// Prices and degrees have one place per city in symmetric instances. In asymmetric ones, all those for
/// leaving come first, then all for entering.
pub(crate) struct OneTree<const SYMMETRIC: bool> {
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
    /// The edge that joins the city that is left out to the spanning tree of all cities, where it is a
    /// leaf.
    leaf_edge: u32,
    /// The two edges of the city that is left out. In symmetric instances, the first one is
    /// `leaf_edge`. In asymmetric ones, the first one leaves the city and the second one enters it.
    closing: [u32; 2],
}

/// The two cheapest edges of one kind at a city, the cheapest one first: what each costs with prices, the
/// city at its other end, and its place in the list.
type CheapestTwo = [(f64, u32, u32); 2];

const NO_EDGES: CheapestTwo = [(f64::INFINITY, NONE, NONE); 2];

/// The cheapest one that does not lead to `other` or come from there.
fn cheapest_without(edges: &CheapestTwo, other: u32) -> (f64, u32, u32) {
    edges[usize::from(edges[0].1 == other)]
}

impl<const SYMMETRIC: bool> OneTree<SYMMETRIC> {
    /// How many prices and degrees there are per city.
    pub(crate) const KINDS: usize = if SYMMETRIC { 1 } else { 2 };
    /// The degree of every city in a tour, for each kind.
    pub(crate) const IN_TOURS: u32 = if SYMMETRIC { 2 } else { 1 };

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
            degrees: vec![0; Self::KINDS * cities],
            left_out: 0,
            leaf_edge: NONE,
            closing: [NONE; 2],
        }
    }

    pub(crate) fn cities(&self) -> usize {
        self.cities
    }

    /// Where the prices and degrees of the two ends of an edge are.
    #[inline]
    pub(crate) fn price_places(cities: usize, edge: &Edge) -> [usize; 2] {
        let [a, b] = edge.ends.map(|city| city as usize);
        [a, b + (Self::KINDS - 1) * cities]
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
    /// There must be at most two required edges at a city, or one arc that leaves it and one that enters it,
    /// and they must not close a cycle, except for a whole tour if there are no other edges left.
    ///
    /// Which city is left out makes a difference. This tries all leaves of the spanning tree of all
    /// cities: without a leaf, the rest is a cheapest spanning tree of the other cities. Its edge there
    /// is the cheapest one at that city, or a required one, and any second required one would be in the
    /// tree as well.
    ///
    /// In asymmetric instances, the city gets the cheapest two arcs on which a tour could pass through
    /// it instead. That can ignore a required one if others can take its place. The bound is valid even
    /// so, but any tour that comes up would be wrong. So these others have to be excluded before.
    ///
    /// The bound is safe for the reasons at [`Check::close`](crate::lower_bound::Check::close): the
    /// tree is the cheapest under exactly the rounded keys, only among those with all required edges.
    /// Two arcs are compared by their rounded sum. That adds at most `eps` * (`size` + cost of the trip)
    /// to the error there, and the margin still covers everything if the trip costs up to 10 times `size`.
    pub(crate) fn build(&mut self, edges: &[Edge], prices: &[f64]) -> Option<f64> {
        let cities = self.cities;
        self.keys.clear();
        self.keys.extend(edges.iter().map(|edge| {
            let [a, b] = Self::price_places(cities, edge).map(|place| prices[place]);
            edge.cost + (a + b)
        }));
        self.join_all(edges);
        if self.order.len() < self.cities {
            return None;
        }

        self.degrees.fill(0);
        for city in &self.order[1..] {
            for place in Self::price_places(cities, &edges[self.via[*city as usize] as usize]) {
                self.degrees[place] += 1;
            }
        }
        // How much the bound rises by leaving out a city, apart from what is the same for every city.
        let mut highest = f64::NEG_INFINITY;
        self.closing = [NONE; 2];
        for (city, &degree) in self.degrees[..self.cities].iter().enumerate() {
            let entering = match SYMMETRIC {
                true => 0,
                false => self.degrees[self.cities + city],
            };
            if degree + entering != 1 {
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
            if !SYMMETRIC {
                let (pair, closing) = self.cheapest_pair(edges, city, NONE)?;
                let rise = pair - key(in_tree);
                if self.closing[0] == NONE || rise > highest {
                    highest = rise;
                    (self.left_out, self.leaf_edge, self.closing) = (city, in_tree, closing);
                }
                continue;
            }
            let others = self.around(city).iter().map(|&[_, edge]| edge);
            let others = others.filter(|&edge| edge != in_tree);
            let second = others.min_by(|&a, &b| key(a).total_cmp(&key(b)))?;
            if self.closing[0] == NONE || key(second) > highest {
                highest = key(second);
                (self.left_out, self.leaf_edge) = (city, in_tree);
                self.closing = [in_tree, second];
            }
        }
        if !SYMMETRIC {
            for place in Self::price_places(cities, &edges[self.leaf_edge as usize]) {
                self.degrees[place] -= 1;
            }
            for place in Self::price_places(cities, &edges[self.closing[0] as usize]) {
                self.degrees[place] += 1;
            }
        }
        for place in Self::price_places(cities, &edges[self.closing[1] as usize]) {
            self.degrees[place] += 1;
        }

        let cost: f64 = self.chosen().map(|edge| edges[edge as usize].cost).sum();
        let (mut value, mut size) = (cost, cost);
        for (price, &degree) in prices.iter().zip(&self.degrees) {
            let degree = f64::from(degree);
            value += price * (degree - f64::from(Self::IN_TOURS));
            size += price.abs() * (degree + 2.0);
        }
        let bound = value - rounding_margin(self.cities) * size;
        Some(if bound.is_finite() {
            bound
        } else {
            f64::NEG_INFINITY
        })
    }

    /// The two cheapest arcs that leave a city, and the two that enter it, all other than `without`.
    fn cheapest_arcs(&self, edges: &[Edge], city: usize, without: u32) -> [CheapestTwo; 2] {
        let mut cheapest = [NO_EDGES; 2];
        for &[other, edge] in self
            .around(city)
            .iter()
            .filter(|around| around[1] != without)
        {
            let enters = edges[edge as usize].ends[1] as usize == city;
            let cheapest = &mut cheapest[usize::from(enters)];
            let found = (self.keys[edge as usize], other, edge);
            // The largest possible costs can lead to infinite keys. Such an edge still counts.
            if cheapest[0].2 == NONE || found.0 < cheapest[0].0 {
                *cheapest = [found, cheapest[0]];
            } else if cheapest[1].2 == NONE || found.0 < cheapest[1].0 {
                cheapest[1] = found;
            }
        }
        cheapest
    }

    /// The cheapest arcs other than `without` on which a tour could leave and enter a city, after what they
    /// cost together with prices. It has to come from another city than it goes on to. `None` if there
    /// are no such arcs.
    fn cheapest_pair(&self, edges: &[Edge], city: usize, without: u32) -> Option<(f64, [u32; 2])> {
        let [leaving, entering] = self.cheapest_arcs(edges, city, without);
        let pairs = leaving.map(|(key, other, edge)| {
            let back = cheapest_without(&entering, other);
            (key + back.0, [edge, back.2])
        });
        let pairs = pairs.into_iter().filter(|pair| !pair.1.contains(&NONE));
        pairs.min_by(|a, b| a.0.total_cmp(&b.0))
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
        let joined = joined.map(|&city| match self.via[city as usize] {
            edge if !SYMMETRIC && edge == self.leaf_edge => self.closing[0],
            edge => edge,
        });
        joined.chain([self.closing[1]])
    }

    pub(crate) fn has_all_required(&self, edges: &[Edge]) -> bool {
        let chosen = self.chosen().filter(|&edge| edges[edge as usize].required);
        chosen.count() == edges.iter().filter(|edge| edge.required).count()
    }

    /// The order of the cities if the 1-tree is a tour.
    pub(crate) fn tour(&self, edges: &[Edge]) -> Option<Vec<usize>> {
        if self.degrees.iter().any(|&degree| degree != Self::IN_TOURS) {
            return None;
        }
        let mut next = vec![[NONE; 2]; self.cities];
        for edge in self.chosen() {
            let [a, b] = edges[edge as usize].ends;
            if !SYMMETRIC {
                // An arc leads only one way, whichever city came before.
                next[a as usize] = [b; 2];
                continue;
            }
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
    /// better tour, and allows for rounding errors. The two arcs at the city that is left out are only
    /// replaced together, so the sums of their keys count.
    pub(crate) fn settle(&self, edges: &mut Vec<Edge>, limit: impl Fn(f64) -> f64) -> usize {
        let key = |edge: u32| self.keys[edge as usize];
        let mut depths = vec![0u32; self.cities];
        for &city in &self.order[1..] {
            depths[city as usize] = depths[self.up[city as usize] as usize] + 1;
        }
        let mut chosen = vec![false; edges.len()];
        self.chosen().for_each(|edge| chosen[edge as usize] = true);
        let mut excluded = vec![false; edges.len()];
        // The cheapest edge that could replace the one above each city, and in symmetric instances,
        // either edge of the city that is left out.
        let mut instead = vec![f64::INFINITY; self.cities];
        let mut third = f64::INFINITY;
        let arcs_left_out = match SYMMETRIC {
            true => [NO_EDGES; 2],
            false => self.cheapest_arcs(edges, self.left_out, NONE),
        };
        let pair = self.closing.map(key).iter().sum::<f64>();
        let mut way = Vec::new();
        for place in (0..edges.len() as u32).filter(|&edge| !chosen[edge as usize]) {
            let [mut a, mut b] = edges[place as usize].ends;
            if !SYMMETRIC && [a, b].contains(&(self.left_out as u32)) {
                // It would replace the pair there by the cheapest one that contains it.
                let leaves = a == self.left_out as u32;
                let other = if leaves { b } else { a };
                let partner = cheapest_without(&arcs_left_out[usize::from(leaves)], other);
                excluded[place as usize] = key(place) + partner.0 > limit(pair);
                continue;
            }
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
        let without = match SYMMETRIC {
            true => [third; 2],
            false => self.closing.map(|edge| {
                let pair = self.cheapest_pair(edges, self.left_out, edge);
                pair.map_or(f64::INFINITY, |(pair, _)| pair)
            }),
        };
        // `now` is what `instead` would replace.
        let mut rate = |place: u32, now: f64, instead: f64| {
            let edge = &mut edges[place as usize];
            edge.detour = instead - now;
            if !edge.required && instead > limit(now) {
                edge.required = true;
                changed += 1;
            }
        };
        for &city in &self.order[1..] {
            let place = self.via[city as usize];
            if place != self.leaf_edge {
                rate(place, key(place), instead[city as usize]);
            }
        }
        for (place, without) in self.closing.into_iter().zip(without) {
            rate(place, if SYMMETRIC { key(place) } else { pair }, without);
        }

        let before = edges.len();
        let mut excluded = excluded.into_iter();
        edges.retain(|_| !excluded.next().expect("there is one for each edge"));
        changed + before - edges.len()
    }
}
