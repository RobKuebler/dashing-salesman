use std::cmp::Ordering;

use crate::cheapest_arcs::CheapestArcs;
use crate::costs::Costs;
use crate::error::Error;
use crate::kd_tree::{KdTree, QUADRANTS};
use crate::watch::Watch;

/// How many candidates a city has, unless there are fewer other cities.
const PER_CITY: usize = 8;
/// How many of them come from each quadrant around the city, if it has that many cities.
const PER_QUADRANT: usize = 2;

/// The candidate set: the few cities that the search considers joining directly to each city.
pub(crate) struct Candidates {
    /// The candidates of all cities, one city after the other, with what the way there costs. For the
    /// search without reversals, these are the arcs out of each city, and the arcs into each one follow.
    all: Vec<(f64, u32)>,
    per_city: usize,
}

impl Candidates {
    /// Returns `None` if the time is up before every city has its candidates. Needs 2 cities.
    pub(crate) fn new<C: Costs>(costs: &C, watch: &mut Watch) -> Result<Option<Self>, Error> {
        Self::starting_with(costs, |_| Vec::new(), watch)
    }

    /// Like [`new`](Self::new), but each city first gets those that `preferred` returns for it, at
    /// most 8 of them. Only for coordinates.
    ///
    /// The locked edge is never a candidate. A dummy city is one of every other city, if need be in
    /// place of its dearest ones.
    pub(crate) fn starting_with<C: Costs>(
        costs: &C,
        preferred: impl Fn(usize) -> Vec<usize>,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let cities = costs.cities();
        let others = cities - 1 - usize::from(costs.locked_edge().is_some());
        let per_city = PER_CITY.min(others);
        let dummy = costs.dummy_city();
        let chosen_by_dummy = dummy.map_or(Vec::new(), &preferred);
        let rank_ends = dummy.is_some() && chosen_by_dummy.len() < per_city;
        // How well each city would do as an end of the path, if prices do not tell.
        let dummies = costs.real_cities()..cities;
        let mut ends = vec![Vec::new(); dummies.len()];
        let tree = costs.coordinates().map(KdTree::new);
        let mut all = Vec::with_capacity(cities * per_city);
        for city in 0..costs.real_cities() {
            if watch.time_is_up()? {
                return Ok(None);
            }
            let chosen = match &tree {
                Some(tree) => around(costs, tree, city, preferred(city), per_city),
                None => spread_out(costs, city, per_city),
            };
            let first = all.len();
            add_row(costs, city, chosen, &mut all);
            let dummies = dummies.clone().zip(&mut ends);
            let dummies = dummies.filter(|&(dummy, _)| !costs.is_locked(city, dummy));
            let mut dummies: Vec<_> = dummies.collect();
            if dummies.is_empty() {
                continue;
            }
            all.truncate(first + per_city - dummies.len());
            let second = if rank_ends {
                second_cheapest(costs, city)
            } else {
                0.0
            };
            for (dummy, ends) in &mut dummies {
                let cost = costs.cost(city, *dummy);
                all.push((cost, *dummy as u32));
                if rank_ends {
                    ends.push((second - cost, city));
                }
            }
            all[first..].sort_unstable_by(by_cost);
        }
        for (dummy, mut ends) in dummies.zip(ends) {
            // A path that ends in a city pays for the dummy city instead of a second edge there.
            ends.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let ends = ends.into_iter().map(|(_, city)| city);
            let mut chosen = chosen_by_dummy.clone();
            fill_up(&mut chosen, ends, per_city);
            add_row(costs, dummy, chosen, &mut all);
        }
        Ok(Some(Self { all, per_city }))
    }

    /// The candidates of a piece of the tour that is searched on its own as the path `costs`. Its
    /// city `i` is the one that was `cities[i]`, and `number` is the reverse, for all of its cities.
    /// `order` visits them from start to end.
    ///
    /// Instead of candidates outside of the piece, a city gets the ones that the path visits right
    /// before or after it. So the random walks of the kicks always find a way on.
    pub(crate) fn within<C: Costs>(
        &self,
        costs: &C,
        cities: &[u32],
        number: impl Fn(u32) -> Option<usize>,
        order: &[usize],
    ) -> Self {
        // Neither the city itself nor the other end of the path can be a candidate. With a row too
        // short, `of` would return those of other cities, and the search would never end.
        assert!(
            cities.len() >= self.per_city + 2,
            "a piece needs at least {} cities",
            self.per_city + 2
        );
        let mut places = vec![0; order.len()];
        for (place, &city) in order.iter().enumerate() {
            places[city] = place;
        }
        let mut all = Vec::with_capacity(cities.len() * self.per_city);
        for (city, &old) in cities.iter().enumerate() {
            let inside = self.of(old).iter().filter_map(|&(_, other)| number(other));
            let mut chosen: Vec<_> = inside
                .filter(|&other| !costs.is_locked(city, other))
                .collect();
            if chosen.len() < self.per_city {
                let place = places[city];
                let close = (1..order.len()).flat_map(|steps| {
                    let before = place.checked_sub(steps);
                    [before, Some(place + steps)].into_iter().flatten()
                });
                // The other end of the path is farther away than the first 8.
                let close = close.filter_map(|place| order.get(place).copied());
                fill_up(&mut chosen, close.take(self.per_city), self.per_city);
            }
            add_row(costs, city, chosen, &mut all);
        }
        Self {
            all,
            per_city: self.per_city,
        }
    }

    /// The cheapest arcs out of and into each city of an asymmetric instance.
    pub(crate) fn from_arcs(arcs: &CheapestArcs) -> Self {
        Self {
            all: arcs
                .out_of
                .iter()
                .chain(&arcs.into)
                .flatten()
                .copied()
                .collect(),
            per_city: arcs.out_of[0].len(),
        }
    }

    /// These candidates for the [halves](crate::crossover::Halves) of the cities `costs` is about. Leaving halves
    /// come first, then entering ones.
    pub(crate) fn of_halves<C: Costs>(&self, costs: &C, halves: &impl Costs) -> Self {
        let cities = costs.cities() as u32;
        let mut all = Vec::with_capacity(2 * cities as usize * self.per_city);
        for city in 0..cities {
            let others = self
                .of(city)
                .iter()
                .map(|&(_, other)| (other + cities) as usize);
            add_row(halves, city as usize, others.collect(), &mut all);
        }
        for city in 0..cities {
            // Without reversals, the arcs into a city have their own list.
            let from = if C::SYMMETRIC {
                self.of(city)
            } else {
                self.into(city)
            };
            let others = from.iter().map(|&(_, other)| other as usize);
            add_row(halves, (city + cities) as usize, others.collect(), &mut all);
        }
        Self {
            all,
            per_city: self.per_city,
        }
    }

    /// The candidates of `city` and what the way there costs, cheapest first.
    #[inline]
    pub(crate) fn of(&self, city: u32) -> &[(f64, u32)] {
        let first = city as usize * self.per_city;
        &self.all[first..first + self.per_city]
    }

    /// The cities to come from on the way into `city`, and what that costs, cheapest first. Only for
    /// asymmetric instances.
    #[inline]
    pub(crate) fn into(&self, city: u32) -> &[(f64, u32)] {
        let first = self.all.len() / 2 + city as usize * self.per_city;
        &self.all[first..first + self.per_city]
    }

    /// All pairs of a city and its candidate, cheapest first. Each pair appears once.
    pub(crate) fn edges(&self) -> Vec<[u32; 2]> {
        let mut edges = Vec::with_capacity(self.all.len());
        for (row, city) in self.all.chunks(self.per_city).zip(0..) {
            let new = |&&(_, other): &&(f64, u32)| {
                city < other || self.of(other).iter().all(|&(_, back)| back != city)
            };
            edges.extend(
                row.iter()
                    .filter(new)
                    .map(|&(cost, other)| (cost, [city, other])),
            );
        }
        edges.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        edges.into_iter().map(|(_, edge)| edge).collect()
    }
}

/// Appends the edges from `city` to the chosen cities, cheapest first.
fn add_row<C: Costs>(costs: &C, city: usize, chosen: Vec<usize>, all: &mut Vec<(f64, u32)>) {
    let first = all.len();
    let edge = |other| (costs.cost(city, other), other as u32);
    all.extend(chosen.into_iter().map(edge));
    all[first..].sort_unstable_by(by_cost);
}

fn by_cost(a: &(f64, u32), b: &(f64, u32)) -> Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

fn second_cheapest<C: Costs>(costs: &C, city: usize) -> f64 {
    let others = (0..costs.real_cities()).filter(|&other| other != city);
    let two = others.fold([f64::INFINITY; 2], |[first, second], other| {
        let cost = costs.cost(city, other);
        [first.min(cost), second.min(first.max(cost))]
    });
    two[1]
}

/// The preferred cities, then the nearest ones in each quadrant, and then the nearest of all others.
fn around<C: Costs>(
    costs: &C,
    tree: &KdTree,
    city: usize,
    preferred: Vec<usize>,
    count: usize,
) -> Vec<usize> {
    let nearest = |count, quadrant| {
        // One more takes the place of the city at the other end of the locked edge.
        let more = usize::from(costs.locked_edge().is_some());
        let found = tree.nearest(city, count + more, quadrant).into_iter();
        found
            .filter(|&other| !costs.is_locked(city, other))
            .take(count)
    };
    let mut chosen = preferred;
    chosen.truncate(count);
    let mut spread: Vec<_> = QUADRANTS
        .into_iter()
        .flat_map(|quadrant| nearest(PER_QUADRANT, Some(quadrant)))
        .collect();
    let distance = |other: usize| costs.cost_without_prices(city, other);
    spread.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    fill_up(&mut chosen, spread, count);
    if chosen.len() < count {
        fill_up(&mut chosen, nearest(count, None), count);
    }
    chosen
}

/// Cheap cities in different directions, without knowing any directions: takes the cheapest city,
/// drops all that are closer to it than to `city`, and repeats. Then adds the cheapest of all
/// others.
fn spread_out<C: Costs>(costs: &C, city: usize, count: usize) -> Vec<usize> {
    // Where costs tie, the first one counts. By beginning behind `city`, not all cities choose the
    // same ones.
    let others = || {
        (city + 1..costs.real_cities())
            .chain(0..city)
            .filter(|&other| !costs.is_locked(city, other))
            .map(|other| (costs.cost(city, other), other))
    };
    let by_cost = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0);

    let mut chosen = Vec::with_capacity(count);
    let mut left: Vec<_> = others().collect();
    while chosen.len() < count {
        let Some(&(_, next)) = left.iter().min_by(|a, b| by_cost(a, b)) else {
            break;
        };
        chosen.push(next);
        let closer = |cost, other| !costs.is_locked(next, other) && costs.cost(next, other) < cost;
        left.retain(|&(cost, other)| other != next && !closer(cost, other));
    }
    if chosen.len() < count {
        let mut cheapest: Vec<_> = others().collect();
        if cheapest.len() > count {
            cheapest.select_nth_unstable_by(count, by_cost);
            cheapest.truncate(count);
        }
        cheapest.sort_unstable_by(by_cost);
        fill_up(
            &mut chosen,
            cheapest.into_iter().map(|(_, other)| other),
            count,
        );
    }
    chosen
}

/// Adds cities that are not among the chosen ones yet, until there are `count`.
fn fill_up(chosen: &mut Vec<usize>, others: impl IntoIterator<Item = usize>, count: usize) {
    for other in others {
        if chosen.len() < count && !chosen.contains(&other) {
            chosen.push(other);
        }
    }
}
