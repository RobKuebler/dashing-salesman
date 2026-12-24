//! The tour that the search changes. The search only goes through the methods here, so another
//! structure could take the place of the array.

/// The most edges one move can exchange. If it may reverse stretches, it is one less, see
/// [`EDGES_WITH_REVERSALS`](crate::search::EDGES_WITH_REVERSALS).
pub(crate) const MAX_EDGES: usize = 5;

/// A move: takes some edges out of a tour and joins their ends in another way.
///
/// The removed edges are numbered in tour order. Edge `i` leads from end `2 * i` to end
/// `2 * i + 1`. So the stretch of the tour that begins at an odd end leads to the end after it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Exchange {
    edges: usize,
    /// Where the city at end `2 * i` is in the tour, in ascending order.
    positions: [u32; MAX_EDGES],
    /// The end that each end gets joined to.
    joined: [u8; 2 * MAX_EDGES],
}

impl Exchange {
    pub(crate) fn new(positions: &[u32], joined: &[u8]) -> Self {
        debug_assert!(positions.is_sorted_by(|a, b| a < b));
        debug_assert_eq!(joined.len(), 2 * positions.len());
        let mut exchange = Self {
            edges: positions.len(),
            positions: [0; MAX_EDGES],
            joined: [0; 2 * MAX_EDGES],
        };
        exchange.positions[..positions.len()].copy_from_slice(positions);
        exchange.joined[..joined.len()].copy_from_slice(joined);
        exchange
    }

    /// The end that gets joined to each end, starting with end 0.
    pub(crate) fn joined(&self) -> &[u8] {
        &self.joined[..2 * self.edges]
    }

    /// How many edges it exchanges.
    pub(crate) fn edges(&self) -> usize {
        self.edges
    }

    /// Where one of these edges begins in the tour.
    pub(crate) fn position(&self, edge: usize) -> usize {
        self.positions[..self.edges][edge] as usize
    }

    /// The other end of the stretch that `end` belongs to.
    pub(crate) fn across(&self, end: usize) -> usize {
        let ends = 2 * self.edges;
        if end % 2 == 1 {
            (end + 1) % ends
        } else {
            (end + ends - 1) % ends
        }
    }

    /// Whether the result is one tour through all cities, not several separate ones.
    pub(crate) fn makes_one_tour(&self) -> bool {
        let mut end = 1;
        let mut stretches = 0;
        loop {
            end = usize::from(self.joined[self.across(end)]);
            stretches += 1;
            if end == 1 {
                return stretches == self.edges;
            }
        }
    }
}

/// An array of cities and the position of each city in it.
pub(crate) struct Tour {
    cities: Vec<u32>,
    positions: Vec<u32>,
    /// Where each move since the last [`keep`](Self::keep) began to write, and how many cities.
    writes: Vec<(usize, usize)>,
    /// The cities that were there before, one move after the other.
    overwritten: Vec<u32>,
    /// Holds what a move is about to write. Only kept to reuse its memory.
    stretches: Vec<u32>,
}

impl Tour {
    pub(crate) fn new(cities: Vec<u32>) -> Self {
        let mut positions = vec![0; cities.len()];
        for (position, &city) in (0..).zip(&cities) {
            positions[city as usize] = position;
        }
        Self {
            cities,
            positions,
            writes: Vec::new(),
            overwritten: Vec::new(),
            stretches: Vec::new(),
        }
    }

    pub(crate) fn order(&self) -> &[u32] {
        &self.cities
    }

    #[inline]
    pub(crate) fn position(&self, city: u32) -> u32 {
        self.positions[city as usize]
    }

    #[inline]
    pub(crate) fn city_at(&self, position: u32) -> u32 {
        self.cities[position as usize]
    }

    #[inline]
    pub(crate) fn next(&self, city: u32) -> u32 {
        let position = self.position(city) as usize + 1;
        self.cities[if position == self.cities.len() {
            0
        } else {
            position
        }]
    }

    #[inline]
    pub(crate) fn prev(&self, city: u32) -> u32 {
        let position = self.position(city) as usize;
        self.cities[if position == 0 {
            self.cities.len() - 1
        } else {
            position - 1
        }]
    }

    /// The city at each end of the edges that `exchange` removes.
    pub(crate) fn ends(&self, exchange: &Exchange) -> [u32; 2 * MAX_EDGES] {
        let mut ends = [0; 2 * MAX_EDGES];
        for edge in 0..exchange.edges {
            ends[2 * edge] = self.city_at(exchange.positions[edge]);
            ends[2 * edge + 1] = self.next(ends[2 * edge]);
        }
        ends
    }

    /// Carries out a move that [makes one tour](Exchange::makes_one_tour). The longest stretch
    /// stays where it is, and all others are written behind it in their new order. Returns the first
    /// position written to, and how many there were.
    pub(crate) fn apply(&mut self, exchange: &Exchange) -> (usize, usize) {
        let edges = exchange.edges;
        let position = |edge: usize| exchange.positions[edge % edges] as usize;
        // Stretch i lies between the edges i and i + 1.
        let length = |stretch: usize| {
            let (before, last) = (position(stretch), position(stretch + 1));
            if last > before {
                last - before
            } else {
                last + self.cities.len() - before
            }
        };
        let longest = (0..edges)
            .max_by_key(|&stretch| length(stretch))
            .expect("a move removes edges");

        self.stretches.clear();
        let mut end = usize::from(exchange.joined[exchange.across(2 * longest + 1)]);
        while end != 2 * longest + 1 {
            let other = exchange.across(end);
            let forwards = end % 2 == 1;
            let stretch = if forwards { end / 2 } else { other / 2 };
            let first = (position(stretch) + 1) % self.cities.len();
            let (one, two) = around(&self.cities, first, length(stretch));
            if forwards {
                self.stretches.extend_from_slice(one);
                self.stretches.extend_from_slice(two);
            } else {
                self.stretches.extend(two.iter().rev());
                self.stretches.extend(one.iter().rev());
            }
            end = usize::from(exchange.joined[other]);
        }

        let first = (position(longest + 1) + 1) % self.cities.len();
        let (one, two) = around(&self.cities, first, self.stretches.len());
        self.overwritten.extend_from_slice(one);
        self.overwritten.extend_from_slice(two);
        self.writes.push((first, self.stretches.len()));
        write(
            &mut self.cities,
            &mut self.positions,
            first,
            &self.stretches,
        );
        (first, self.stretches.len())
    }

    /// Takes back the last move and returns the same as [`apply`](Self::apply), or `None` if there is
    /// no move since the last [`keep`](Self::keep).
    pub(crate) fn undo(&mut self) -> Option<(usize, usize)> {
        let (first, count) = self.writes.pop()?;
        let begin = self.overwritten.len() - count;
        write(
            &mut self.cities,
            &mut self.positions,
            first,
            &self.overwritten[begin..],
        );
        self.overwritten.truncate(begin);
        Some((first, count))
    }

    /// Makes all moves so far final.
    pub(crate) fn keep(&mut self) {
        self.writes.clear();
        self.overwritten.clear();
    }
}

/// `count` cities from position `first` on. The second part begins at position 0.
fn around(cities: &[u32], first: usize, count: usize) -> (&[u32], &[u32]) {
    let until_end = count.min(cities.len() - first);
    (
        &cities[first..first + until_end],
        &cities[..count - until_end],
    )
}

/// Puts `new` into the tour from position `first` on, and continues at position 0 after the end.
fn write(cities: &mut [u32], positions: &mut [u32], first: usize, new: &[u32]) {
    let (one, two) = new.split_at(new.len().min(cities.len() - first));
    for (first, part) in [(first, one), (0, two)] {
        cities[first..first + part.len()].copy_from_slice(part);
        for (position, &city) in (first as u32..).zip(part) {
            positions[city as usize] = position;
        }
    }
}
