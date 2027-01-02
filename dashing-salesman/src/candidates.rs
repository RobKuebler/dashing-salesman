use std::cmp::Ordering;
use std::sync::atomic::AtomicBool;

use crate::cheapest_arcs::CheapestArcs;
use crate::costs::Costs;
use crate::error::Error;
use crate::kd_tree::{KdTree, QUADRANTS};
use crate::rows::for_rows;
use crate::watch::Watch;

/// How many candidates a city has, unless there are fewer other cities.
const PER_CITY: usize = 8;
/// How many of the cheapest cities in a row of a matrix can become candidates.
const FEW: usize = 4 * PER_CITY;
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
    pub(crate) fn new<C: Costs>(
        costs: &C,
        threads: usize,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        Self::starting_with(costs, |_| Vec::new(), threads, watch)
    }

    /// Like [`new`](Self::new) for a matrix, but only looks at the cities that are `known` for each one. Needs
    /// enough of them, which is 8 that are neither the city itself nor locked to it.
    pub(crate) fn among<C: Costs>(
        costs: &C,
        known: &[Vec<u32>],
        threads: usize,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let others = |city: usize| {
            let known = known[city].iter().map(|&other| other as usize);
            let real = known.filter(|&other| other < costs.real_cities());
            real.map(move |other| (costs.cost(city, other), other))
        };
        let choose = |city, count| spread_out(between(costs), others(city), count);
        Self::chosen_by(costs, choose, others, Vec::new(), threads, watch)
    }

    /// Like [`new`](Self::new), but each city first gets those that `preferred` returns for it, at
    /// most 8 of them. For a matrix, it then gets only those, unless there are none.
    ///
    /// The locked edge is never a candidate. A dummy city is one of every other city, if need be in
    /// place of its dearest ones.
    pub(crate) fn starting_with<C: Costs>(
        costs: &C,
        preferred: impl Fn(usize) -> Vec<usize> + Sync,
        threads: usize,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let tree = costs.coordinates().map(KdTree::new);
        let sample = &sample_of(costs.real_cities());
        let choose = |city, count| {
            let preferred = preferred(city);
            match &tree {
                Some(tree) => around(costs, tree, city, preferred, count),
                None if preferred.is_empty() => spread_out_in_row(costs, city, sample, count),
                None => preferred,
            }
        };
        let chosen_by_dummy = costs.dummy_city().map_or(Vec::new(), &preferred);
        let others = |city| others_of(costs, city);
        Self::chosen_by(costs, choose, others, chosen_by_dummy, threads, watch)
    }

    /// Puts the candidates together that `choose` returns for a city and their number. A dummy city first gets
    /// `chosen_by_dummy`, and then the best ends of the path, judging by what the `others` of each city cost.
    fn chosen_by<C: Costs, I: Iterator<Item = (f64, usize)>>(
        costs: &C,
        choose: impl Fn(usize, usize) -> Vec<usize> + Sync,
        others: impl Fn(usize) -> I + Sync,
        chosen_by_dummy: Vec<usize>,
        threads: usize,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let cities = costs.cities();
        let most = cities - 1 - usize::from(costs.locked_edge().is_some());
        let per_city = PER_CITY.min(most);
        let dummy = costs.dummy_city();
        let rank_ends = dummy.is_some() && chosen_by_dummy.len() < per_city;
        let add_city = |city: usize, all: &mut Vec<_>, ends: &mut Vec<_>| {
            let first = all.len();
            add_row(costs, city, choose(city, per_city), all);
            let Some(dummy) = dummy.filter(|&dummy| !costs.is_locked(city, dummy)) else {
                return;
            };
            let cost = costs.cost(city, dummy);
            all.truncate(first + per_city - 1);
            all.push((cost, dummy as u32));
            all[first..].sort_unstable_by(by_cost);
            // How well the city would do as an end of the path, if prices do not tell.
            if rank_ends {
                ends.push((second_cheapest(others(city)) - cost, city));
            }
        };
        let state = Watch::new(watch.limit, watch.stop);
        let (blocks, _) = for_rows(
            costs.real_cities(),
            threads,
            watch.stop,
            state,
            |watch, rows| {
                let mut all = Vec::with_capacity(rows.len() * per_city);
                let mut ends = Vec::new();
                for city in rows {
                    if watch.time_is_up()? {
                        return Ok(None);
                    }
                    add_city(city, &mut all, &mut ends);
                }
                Ok(Some((all, ends)))
            },
        )?;
        let mut all = Vec::with_capacity(cities * per_city);
        let mut ends = Vec::new();
        for block in blocks {
            let Some((rows, ends_in_block)) = block? else {
                return Ok(None);
            };
            all.extend(rows);
            ends.extend(ends_in_block);
        }
        if let Some(dummy) = dummy {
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
fn cheapest_of(others: impl Iterator<Item = (f64, usize)>, count: usize) -> Vec<(f64, usize)> {
    let by_cost = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0);
    let mut cheapest = Vec::with_capacity(2 * count);
    // Hardly any city gets below this for long, so nearly all are done after one comparison.
    let mut limit = f64::INFINITY;
    for other in others {
        if other.0 < limit {
            cheapest.push(other);
            if cheapest.len() == 2 * count {
                limit = cheapest.select_nth_unstable_by(count - 1, by_cost).1.0;
                cheapest.truncate(count);
            }
        }
    }
    cheapest.sort_unstable_by(by_cost);
    cheapest.truncate(count);
    cheapest
}

/// Evenly spread among all cities, about twice the square root of their number. The cheapest arcs of a city can all
/// stay within a cluster, and arcs to these lead out of it. They need not be the cheapest that do, so there can be
/// few, and the work grows much slower than the matrix.
fn sample_of(cities: usize) -> Vec<usize> {
    let sample = (2 * cities.isqrt()).max(PER_CITY * PER_CITY).min(cities);
    (0..sample).map(|i| i * cities / sample).collect()
}

/// Arcs from each city to [cheap ones in different directions](spread_out), chosen among a [sample](sample_of)
/// of all cities.
pub(crate) fn arcs_to_sample<C: Costs>(
    costs: &C,
    threads: usize,
    stop: &AtomicBool,
) -> Result<Vec<[u32; 2]>, Error> {
    let cities = costs.cities();
    let sample = sample_of(cities);
    // What they cost among themselves, in one place. Everywhere in a large matrix, they would be slow to read.
    let rows = sample
        .iter()
        .map(|&from| sample.iter().map(move |&to| (from, to)));
    let among: Vec<_> = rows
        .flatten()
        .map(|(from, to)| costs.cost(from, to))
        .collect();
    let (arcs, _) = for_rows(cities, threads, stop, (), |(), rows| {
        let arcs_of = |city: usize| {
            let others = sample
                .iter()
                .enumerate()
                .filter(|&(_, &other)| other != city);
            let others = others.map(|(place, &other)| (costs.cost(city, other), place));
            let between = |a: usize, b: usize| among[a * sample.len() + b];
            let chosen = spread_out(between, others, PER_CITY.min(sample.len() - 1));
            let arc = |place: usize| [city as u32, sample[place] as u32];
            chosen.into_iter().map(arc).collect::<Vec<_>>()
        };
        rows.flat_map(arcs_of).collect::<Vec<_>>()
    })?;
    Ok(arcs.concat())
}

/// [Cheap cities in different directions](spread_out) among the cheapest ones in the row of `city` and the `sample`.
fn spread_out_in_row<C: Costs>(
    costs: &C,
    city: usize,
    sample: &[usize],
    count: usize,
) -> Vec<usize> {
    let mut others = cheapest_of(others_of(costs, city), FEW);
    for &other in sample {
        let known = other == city || others.iter().any(|&(_, known)| known == other);
        if !known && !costs.is_locked(city, other) {
            others.push((costs.cost(city, other), other));
        }
    }
    spread_out(between(costs), others.into_iter(), count)
}

/// What it costs to go between two cities, for [`spread_out`]. Those at the ends of the locked edge are never close.
fn between<C: Costs>(costs: &C) -> impl Fn(usize, usize) -> f64 {
    |a, b| {
        if costs.is_locked(a, b) {
            f64::INFINITY
        } else {
            costs.cost(a, b)
        }
    }
}

/// Cheap cities in different directions, without knowing any directions: takes the cheapest city,
/// drops all that are closer to it than to `city`, and repeats. Then adds the cheapest of all
/// others.
fn spread_out(
    between: impl Fn(usize, usize) -> f64,
    others: impl Iterator<Item = (f64, usize)>,
    count: usize,
) -> Vec<usize> {
    let by_cost = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0);

    let others: Vec<_> = others.collect();
    let Some(&(_, mut next)) = others.iter().min_by(|a, b| by_cost(a, b)) else {
        return Vec::new();
    };
    let mut chosen = vec![next];
    let stays = |next: usize, (cost, other): (f64, usize)| {
        let closer = between(next, other) < cost;
        (other != next) & !closer
    };
    let mut left = others.clone();
    // Without branches, because there is no telling which ones stay.
    let drop_close = |next: usize, left: &mut Vec<_>| {
        let mut kept = 0;
        for at in 0..left.len() {
            let arc = left[at];
            left[kept] = arc;
            kept += usize::from(stays(next, arc));
        }
        left.truncate(kept);
    };
    drop_close(next, &mut left);
    while chosen.len() < count {
        let Some(&(_, nearest)) = left.iter().min_by(|a, b| by_cost(a, b)) else {
            break;
        };
        next = nearest;
        chosen.push(next);
        drop_close(next, &mut left);
    }
    if chosen.len() < count {
        let cheapest = cheapest_of(others.into_iter(), count).into_iter();
        fill_up(&mut chosen, cheapest.map(|(_, other)| other), count);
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
