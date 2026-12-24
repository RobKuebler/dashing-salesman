/// Boxes with at most this many cities are not split further.
const LEAF_CITIES: usize = 6;

pub(crate) const QUADRANTS: [[bool; 2]; 4] =
    [[false, false], [false, true], [true, false], [true, true]];

/// Finds the nearest cities without looking at all of them, by sorting them into nested boxes.
///
/// It compares squared straight-line distances, calculated with the same steps as the costs. Every
/// metric only rounds the root of that number, so the nearest cities are also the cheapest ones in
/// every metric.
pub(crate) struct KdTree {
    /// Every city with its x and y. Those of a box lie next to each other, removed ones at the end
    /// of their leaf.
    cities: Vec<([f64; 2], usize)>,
    /// Where each city is in `cities`.
    places: Vec<usize>,
    /// The first one holds all cities.
    regions: Vec<Region>,
}

/// A box around some cities.
struct Region {
    lowest: [f64; 2],
    highest: [f64; 2],
    /// Where its cities begin.
    first: usize,
    /// How many of its cities were not removed.
    left: usize,
    /// The two boxes it is split into, unless it is a leaf.
    halves: Option<[usize; 2]>,
}

struct Search {
    city: usize,
    at: [f64; 2],
    count: usize,
    quadrant: Option<[bool; 2]>,
    /// The nearest cities so far and their squared distances, nearest first.
    found: Vec<(f64, usize)>,
}

impl KdTree {
    pub(crate) fn new(xy: &[[f64; 2]]) -> Self {
        let mut tree = Self {
            cities: xy.iter().copied().zip(0..).collect(),
            places: vec![0; xy.len()],
            regions: Vec::new(),
        };
        tree.split(0, xy.len());
        for (place, &(_, city)) in tree.cities.iter().enumerate() {
            tree.places[city] = place;
        }
        tree
    }

    /// Makes a box of the cities from place `first` to before `end`, and returns its number.
    fn split(&mut self, first: usize, end: usize) -> usize {
        let cities = &mut self.cities[first..end];
        let mut lowest = [f64::INFINITY; 2];
        let mut highest = [f64::NEG_INFINITY; 2];
        for (position, _) in cities.iter() {
            for axis in 0..2 {
                lowest[axis] = lowest[axis].min(position[axis]);
                highest[axis] = highest[axis].max(position[axis]);
            }
        }
        let number = self.regions.len();
        self.regions.push(Region {
            lowest,
            highest,
            first,
            left: cities.len(),
            halves: None,
        });
        if cities.len() > LEAF_CITIES {
            let axis = usize::from(highest[1] - lowest[1] > highest[0] - lowest[0]);
            let half = cities.len() / 2;
            cities.select_nth_unstable_by(half, |a, b| a.0[axis].total_cmp(&b.0[axis]));
            let halves = [
                self.split(first, first + half),
                self.split(first + half, end),
            ];
            self.regions[number].halves = Some(halves);
        }
        number
    }

    /// No later search finds `city`. It must not have been removed before.
    pub(crate) fn remove(&mut self, city: usize) {
        let place = self.places[city];
        let mut number = 0;
        while let Some([low, high]) = self.regions[number].halves {
            self.regions[number].left -= 1;
            number = if place < self.regions[high].first {
                low
            } else {
                high
            };
        }
        let leaf = &mut self.regions[number];
        leaf.left -= 1;
        let last = leaf.first + leaf.left;
        debug_assert!(place <= last, "city {city} was removed before");
        self.cities.swap(place, last);
        self.places[self.cities[place].1] = place;
        self.places[city] = last;
    }

    /// The `count` nearest cities to `city`, or all if there are fewer, nearest first. `city` itself
    /// does not count, and may be one that was removed.
    ///
    /// `quadrant` limits the search to one side in x and one in y: `true` for cities whose
    /// coordinate is at least that of `city`, `false` for those below. So every other city is in
    /// exactly one quadrant.
    pub(crate) fn nearest(
        &self,
        city: usize,
        count: usize,
        quadrant: Option<[bool; 2]>,
    ) -> Vec<usize> {
        let mut search = Search {
            city,
            at: self.cities[self.places[city]].0,
            count,
            quadrant,
            found: Vec::with_capacity(count.min(self.regions[0].left)),
        };
        self.look_into(&self.regions[0], &mut search);
        search.found.into_iter().map(|(_, city)| city).collect()
    }

    fn look_into(&self, region: &Region, search: &mut Search) {
        let Some(halves) = region.halves else {
            for &(position, city) in &self.cities[region.first..region.first + region.left] {
                search.look_at(position, city);
            }
            return;
        };
        let mut halves = halves.map(|half| {
            let half = &self.regions[half];
            (search.distance_to(half), half)
        });
        if halves[1].0 < halves[0].0 {
            halves.swap(0, 1);
        }
        for (distance, half) in halves {
            if distance < search.limit() {
                self.look_into(half, search);
            }
        }
    }
}

impl Search {
    /// Only cities with a smaller squared distance are still of interest.
    fn limit(&self) -> f64 {
        if self.found.len() < self.count {
            f64::INFINITY
        } else {
            self.found.last().map_or(0.0, |farthest| farthest.0)
        }
    }

    fn look_at(&mut self, position: [f64; 2], city: usize) {
        let outside = |quadrant: [bool; 2]| {
            (0..2).any(|axis| (position[axis] >= self.at[axis]) != quadrant[axis])
        };
        if city == self.city || self.quadrant.is_some_and(outside) {
            return;
        }
        let distance = squared([0, 1].map(|axis| position[axis] - self.at[axis]));
        if distance < self.limit() {
            if self.found.len() == self.count {
                self.found.pop();
            }
            let place = self.found.partition_point(|other| other.0 <= distance);
            self.found.insert(place, (distance, city));
        }
    }

    /// At most the squared distance to any city left in the box that is in the right quadrant.
    /// Rounding cannot make it larger, because every step rounds in the same direction as for the
    /// city.
    fn distance_to(&self, region: &Region) -> f64 {
        // A box that only touches the city's own x or y holds nothing below it. Without the `=`,
        // cities on a line along an axis would all be looked at.
        let outside = |quadrant: [bool; 2]| {
            (0..2).any(|axis| {
                if quadrant[axis] {
                    region.highest[axis] < self.at[axis]
                } else {
                    region.lowest[axis] >= self.at[axis]
                }
            })
        };
        if region.left == 0 || self.quadrant.is_some_and(outside) {
            return f64::INFINITY;
        }
        squared([0, 1].map(|axis| {
            (region.lowest[axis] - self.at[axis])
                .max(self.at[axis] - region.highest[axis])
                .max(0.0)
        }))
    }
}

fn squared([width, height]: [f64; 2]) -> f64 {
    width * width + height * height
}
