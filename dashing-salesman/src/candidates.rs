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
    /// The candidates of all cities, one city after the other, with what the way there costs.
    all: Vec<(f64, u32)>,
    per_city: usize,
}

impl Candidates {
    /// Returns `None` if the time is up before every city has its candidates. Needs 2 cities.
    pub(crate) fn new<C: Costs>(costs: &C, watch: &mut Watch) -> Result<Option<Self>, Error> {
        Self::starting_with(costs, |_| Vec::new(), watch)
    }

    /// Like [`new`](Self::new), but each city first gets those that `preferred` returns for it, at
    /// most 8. Only for coordinates.
    pub(crate) fn starting_with<C: Costs>(
        costs: &C,
        preferred: impl Fn(usize) -> Vec<usize>,
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let cities = costs.cities();
        let per_city = PER_CITY.min(cities - 1);
        let tree = costs.coordinates().map(KdTree::new);
        let mut all = Vec::with_capacity(cities * per_city);
        for city in 0..cities {
            if watch.time_is_up()? {
                return Ok(None);
            }
            let chosen = match &tree {
                Some(tree) => around(costs, tree, city, preferred(city), per_city),
                None => spread_out(costs, city, per_city),
            };
            let first = all.len();
            all.extend(
                chosen
                    .into_iter()
                    .map(|other| (costs.cost(city, other), other as u32)),
            );
            all[first..].sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        Ok(Some(Self { all, per_city }))
    }

    /// The candidates of `city` and what the way there costs, cheapest first.
    #[inline]
    pub(crate) fn of(&self, city: u32) -> &[(f64, u32)] {
        let first = city as usize * self.per_city;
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

/// The preferred cities, then the nearest ones in each quadrant, and then the nearest of all others.
fn around<C: Costs>(
    costs: &C,
    tree: &KdTree,
    city: usize,
    preferred: Vec<usize>,
    count: usize,
) -> Vec<usize> {
    let mut chosen = preferred;
    let mut spread: Vec<_> = QUADRANTS
        .into_iter()
        .flat_map(|quadrant| tree.nearest(city, PER_QUADRANT, Some(quadrant)))
        .collect();
    let distance = |other: usize| costs.cost_without_prices(city, other);
    spread.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    fill_up(&mut chosen, spread, count);
    if chosen.len() < count {
        fill_up(&mut chosen, tree.nearest(city, count, None), count);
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
        (city + 1..costs.cities())
            .chain(0..city)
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
        left.retain(|&(cost, other)| other != next && costs.cost(next, other) >= cost);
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
