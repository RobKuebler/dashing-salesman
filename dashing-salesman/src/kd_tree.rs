use std::ops::Range;

use crate::costs::{Rounding, length};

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
        squared(region.offset_from(self.at))
    }
}

impl Region {
    /// How far the box is from a point in x and y. Rounding cannot make it larger than for a city in
    /// the box, because every step rounds in the same direction as for the city.
    #[inline]
    fn offset_from(&self, at: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|axis| {
            (self.lowest[axis] - at[axis])
                .max(at[axis] - self.highest[axis])
                .max(0.0)
        })
    }
}

/// Finds edges that are cheap with city prices. The cities are listed in some order, and a search
/// leaves out a stretch of that list.
pub(crate) struct PricedKdTree<'a> {
    tree: &'a KdTree,
    /// For each place in `tree.cities`.
    cities: Vec<Label>,
    /// For each box.
    regions: Vec<Label>,
}

/// What a search needs to know about a city, or about all cities in a box.
#[derive(Clone, Copy)]
struct Label {
    lowest_price: f64,
    /// The first and last place in the list.
    places: [u32; 2],
}

struct PricedSearch {
    at: [f64; 2],
    price: f64,
    left_out: Range<u32>,
    /// The cheapest edge so far leads there.
    found: Option<usize>,
    /// Only edges that cost less are still of interest.
    limit: f64,
}

/// Collects all edges up to a limit from one city to those in a stretch of the list.
struct Collection<'a> {
    city: u32,
    at: [f64; 2],
    price: f64,
    within: Range<u32>,
    limit: f64,
    /// Stops once there are more than this many in `found`.
    most: usize,
    found: &'a mut Vec<[u32; 2]>,
}

impl<'a> PricedKdTree<'a> {
    /// `places` says where each city is in the list. No city may have been removed from `tree`.
    pub(crate) fn new(tree: &'a KdTree, prices: &[f64], places: &[u32]) -> Self {
        let label = |&(_, city): &(_, usize)| Label {
            lowest_price: prices[city],
            places: [places[city]; 2],
        };
        let cities: Vec<_> = tree.cities.iter().map(label).collect();
        let mut regions = vec![cities[0]; tree.regions.len()];
        // Every box comes before the two that it is split into.
        for (number, region) in tree.regions.iter().enumerate().rev() {
            let inside = match region.halves {
                Some(halves) => &halves.map(|half| regions[half])[..],
                None => &cities[region.first..region.first + region.left],
            };
            let both = |a: Label, b: &Label| Label {
                lowest_price: a.lowest_price.min(b.lowest_price),
                places: [a.places[0].min(b.places[0]), a.places[1].max(b.places[1])],
            };
            regions[number] = inside[1..].iter().fold(inside[0], both);
        }
        Self {
            tree,
            cities,
            regions,
        }
    }

    /// The other end of the cheapest edge from `city` to a city outside of the stretch `left_out`, if
    /// it costs less than `limit` with prices. `city` itself has to be in the stretch.
    pub(crate) fn cheapest_edge<R: Rounding>(
        &self,
        city: usize,
        left_out: Range<u32>,
        limit: f64,
    ) -> Option<usize> {
        let place = self.tree.places[city];
        debug_assert!(left_out.contains(&self.cities[place].places[0]));
        let mut search = PricedSearch {
            at: self.tree.cities[place].0,
            price: self.cities[place].lowest_price,
            left_out,
            found: None,
            limit,
        };
        self.look_into::<R>(0, &mut search);
        search.found
    }

    /// Adds every edge from `city` to a city in the stretch `within` to `found` that costs at most
    /// `limit` with prices. Stops once there are more than `most` in `found`. `city` itself must not be
    /// in the stretch.
    pub(crate) fn edges_up_to<R: Rounding>(
        &self,
        city: usize,
        within: Range<u32>,
        limit: f64,
        most: usize,
        found: &mut Vec<[u32; 2]>,
    ) {
        let place = self.tree.places[city];
        debug_assert!(!within.contains(&self.cities[place].places[0]));
        let mut collection = Collection {
            city: city as u32,
            at: self.tree.cities[place].0,
            price: self.cities[place].lowest_price,
            within,
            limit,
            most,
            found,
        };
        self.collect::<R>(0, &mut collection);
    }

    fn collect<R: Rounding>(&self, region: usize, collection: &mut Collection) {
        if collection.found.len() > collection.most {
            return;
        }
        let offset = self.tree.regions[region].offset_from(collection.at);
        if collection.cost::<R>(offset, self.regions[region]) > collection.limit {
            return;
        }
        let region = &self.tree.regions[region];
        if let Some(halves) = region.halves {
            halves
                .into_iter()
                .for_each(|half| self.collect::<R>(half, collection));
            return;
        }
        for place in region.first..region.first + region.left {
            let (position, city) = self.tree.cities[place];
            let offset = [0, 1].map(|axis| position[axis] - collection.at[axis]);
            let label = self.cities[place];
            // Outside of the stretch the cost is infinite, but the limit can be too.
            let inside = collection.within.contains(&label.places[0]);
            if inside && collection.cost::<R>(offset, label) <= collection.limit {
                collection.found.push([collection.city, city as u32]);
            }
        }
    }

    fn look_into<R: Rounding>(&self, region: usize, search: &mut PricedSearch) {
        let region = &self.tree.regions[region];
        let Some(halves) = region.halves else {
            for place in region.first..region.first + region.left {
                let (position, city) = self.tree.cities[place];
                let offset = [0, 1].map(|axis| position[axis] - search.at[axis]);
                let cost = search.cost::<R>(offset, self.cities[place]);
                if cost < search.limit {
                    (search.limit, search.found) = (cost, Some(city));
                }
            }
            return;
        };
        let mut halves = halves.map(|half| {
            let offset = self.tree.regions[half].offset_from(search.at);
            (search.cost::<R>(offset, self.regions[half]), half)
        });
        if halves[1].0 < halves[0].0 {
            halves.swap(0, 1);
        }
        for (lowest_cost, half) in halves {
            if lowest_cost < search.limit {
                self.look_into::<R>(half, search);
            }
        }
    }
}

impl PricedSearch {
    /// For a city, exactly the cost with prices that [`Priced`](crate::costs::Priced) and the trees
    /// use. For a box, at most that of any city in it: `offset` and the lowest price are at most those
    /// of the city, they go through the same steps, and none of these turns smaller numbers into a
    /// larger result, rounding included. So no edge below the limit is missed.
    #[inline]
    fn cost<R: Rounding>(&self, offset: [f64; 2], label: Label) -> f64 {
        let [first, last] = label.places;
        if self.left_out.start <= first && last < self.left_out.end {
            return f64::INFINITY;
        }
        length::<R>(offset) + (self.price + label.lowest_price)
    }
}

impl Collection<'_> {
    /// The same as [`PricedSearch::cost`], but infinite outside of the stretch.
    #[inline]
    fn cost<R: Rounding>(&self, offset: [f64; 2], label: Label) -> f64 {
        let [first, last] = label.places;
        if last < self.within.start || self.within.end <= first {
            return f64::INFINITY;
        }
        length::<R>(offset) + (self.price + label.lowest_price)
    }
}

fn squared([width, height]: [f64; 2]) -> f64 {
    width * width + height * height
}
