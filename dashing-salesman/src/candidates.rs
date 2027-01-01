use std::cmp::Ordering;

use crate::cheapest_arcs::CheapestArcs;
use crate::costs::Costs;
use crate::error::Error;
use crate::kd_tree::{KdTree, QUADRANTS};
use crate::rows::for_rows;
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

    /// Like [`new`](Self::new) for a matrix, but only takes the cheapest ones, which is much faster.
    pub(crate) fn cheapest<C: Costs>(costs: &C, watch: &mut Watch) -> Result<Option<Self>, Error> {
        let others = costs.cities() - 1 - usize::from(costs.locked_edge().is_some());
        let cheapest = |city| {
            // A dummy city chooses the ends of the path as usual.
            if Some(city) == costs.dummy_city() {
                return Vec::new();
            }
            cheapest_of(others_of(costs, city), PER_CITY.min(others))
        };
        Self::starting_with(costs, cheapest, watch)
    }

    /// Like [`new`](Self::new) for a matrix, but only looks at the cities that are `known` for each one. Needs
    /// enough of them, which is 8 that are neither the city itself nor locked to it.
    pub(crate) fn among<C: Costs>(
        costs: &C,
        known: &[Vec<u32>],
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let others = |city: usize| {
            let known = known[city].iter().map(|&other| other as usize);
            let real = known.filter(|&other| other < costs.real_cities());
            real.map(move |other| (costs.cost(city, other), other))
        };
        let choose = |city, count| spread_out(costs, others(city), count);
        Self::chosen_by(costs, choose, others, Vec::new(), watch)
    }

    /// Like [`new`](Self::new), but each city first gets those that `preferred` returns for it, at
    /// most 8 of them. For a matrix, it then gets only those, unless there are none.
    ///
    /// The locked edge is never a candidate. A dummy city is one of every other city, if need be in
    /// place of its dearest ones.
    pub(crate) fn starting_with<C: Costs>(
        costs: &C,
        preferred: impl Fn(usize) -> Vec<usize>,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let tree = costs.coordinates().map(KdTree::new);
        let choose = |city, count| {
            let preferred = preferred(city);
            match &tree {
                Some(tree) => around(costs, tree, city, preferred, count),
                None if preferred.is_empty() => spread_out(costs, others_of(costs, city), count),
                None => preferred,
            }
        };
        let chosen_by_dummy = costs.dummy_city().map_or(Vec::new(), &preferred);
        let others = |city| others_of(costs, city);
        Self::chosen_by(costs, choose, others, chosen_by_dummy, watch)
    }

    /// Puts the candidates together that `choose` returns for a city and their number. A dummy city first gets
    /// `chosen_by_dummy`, and then the best ends of the path, judging by what the `others` of each city cost.
    fn chosen_by<C: Costs, I: Iterator<Item = (f64, usize)>>(
        costs: &C,
        choose: impl Fn(usize, usize) -> Vec<usize>,
        others: impl Fn(usize) -> I,
        chosen_by_dummy: Vec<usize>,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let cities = costs.cities();
        let most = cities - 1 - usize::from(costs.locked_edge().is_some());
        let per_city = PER_CITY.min(most);
        let dummy = costs.dummy_city();
        let rank_ends = dummy.is_some() && chosen_by_dummy.len() < per_city;
        // How well each city would do as an end of the path, if prices do not tell.
        let dummies = costs.real_cities()..cities;
        let mut ends = vec![Vec::new(); dummies.len()];
        let mut all = Vec::with_capacity(cities * per_city);
        for city in 0..costs.real_cities() {
            if watch.time_is_up()? {
                return Ok(None);
            }
            let first = all.len();
            add_row(costs, city, choose(city, per_city), &mut all);
            let dummies = dummies.clone().zip(&mut ends);
            let dummies = dummies.filter(|&(dummy, _)| !costs.is_locked(city, dummy));
            let mut dummies: Vec<_> = dummies.collect();
            if dummies.is_empty() {
                continue;
            }
            all.truncate(first + per_city - dummies.len());
            let second = if rank_ends {
                second_cheapest(others(city))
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

fn second_cheapest(others: impl Iterator<Item = (f64, usize)>) -> f64 {
    let two = others.fold([f64::INFINITY; 2], |[first, second], (cost, _)| {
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

/// All cities that `city` may lead to, with what that costs.
fn others_of<C: Costs>(costs: &C, city: usize) -> impl Iterator<Item = (f64, usize)> + Clone {
    // Where costs tie, the first one counts. By beginning behind `city`, not all cities choose the
    // same ones.
    (city + 1..costs.real_cities())
        .chain(0..city)
        .filter(move |&other| !costs.is_locked(city, other))
        .map(move |other| (costs.cost(city, other), other))
}

/// The `count` cities among the `others` that cost the least, cheapest first.
fn cheapest_of(others: impl Iterator<Item = (f64, usize)>, count: usize) -> Vec<usize> {
    let by_cost = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0);
    let mut cheapest: Vec<_> = others.collect();
    if cheapest.len() > count {
        cheapest.select_nth_unstable_by(count, by_cost);
        cheapest.truncate(count);
    }
    cheapest.sort_unstable_by(by_cost);
    cheapest.into_iter().map(|(_, other)| other).collect()
}

/// Arcs from each city to [cheap ones in different directions](spread_out), or `None` if the time is up before.
pub(crate) fn spread_out_arcs<C: Costs>(
    costs: &C,
    threads: usize,
    watch: &mut Watch,
) -> Result<Option<Vec<[u32; 2]>>, Error> {
    let state = Watch::new(watch.limit, watch.stop);
    let (arcs, _) = for_rows(costs.cities(), threads, watch.stop, state, |watch, rows| {
        let mut arcs = Vec::with_capacity(rows.len() * PER_CITY);
        for city in rows {
            if watch.time_is_up()? {
                return Ok(None);
            }
            let chosen = spread_out(costs, others_of(costs, city), PER_CITY);
            arcs.extend(chosen.into_iter().map(|other| [city as u32, other as u32]));
        }
        Ok(Some(arcs))
    })?;
    let arcs: Result<Option<Vec<_>>, Error> = arcs.into_iter().collect::<Result<_, _>>();
    Ok(arcs?.map(|arcs| arcs.concat()))
}

/// Cheap cities in different directions, without knowing any directions: takes the cheapest city,
/// drops all that are closer to it than to `city`, and repeats. Then adds the cheapest of all
/// others.
fn spread_out<C: Costs>(
    costs: &C,
    others: impl Iterator<Item = (f64, usize)> + Clone,
    count: usize,
) -> Vec<usize> {
    let by_cost = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0);

    let mut chosen = Vec::with_capacity(count);
    let mut left: Vec<_> = others.clone().collect();
    while chosen.len() < count {
        let Some(&(_, next)) = left.iter().min_by(|a, b| by_cost(a, b)) else {
            break;
        };
        chosen.push(next);
        let closer = |cost, other| !costs.is_locked(next, other) && costs.cost(next, other) < cost;
        left.retain(|&(cost, other)| other != next && !closer(cost, other));
    }
    if chosen.len() < count {
        fill_up(&mut chosen, cheapest_of(others, count), count);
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
