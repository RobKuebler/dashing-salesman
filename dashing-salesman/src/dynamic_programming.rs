use crate::costs::Costs;
use crate::instance::EndpointMode;

/// Beyond this, dynamic programming takes too long to return at once.
pub(crate) const MAX_CITIES: usize = 14;

/// Finds an optimal order with the method of Held and Karp: the cheapest way to visit a set of
/// cities and end in one of them follows from the cheapest ways to visit all but that one.
///
/// Meant for up to [`MAX_CITIES`] cities. Time and memory double with each further one.
pub(crate) fn best_order<C: Costs>(costs: &C, endpoints: EndpointMode) -> Vec<usize> {
    let cities = costs.cities();
    if cities == 1 {
        return vec![0];
    }
    let start = match endpoints {
        EndpointMode::RoundTrip => Some(0),
        EndpointMode::FixedStart { start } | EndpointMode::FixedStartAndEnd { start, .. } => {
            Some(start)
        }
        EndpointMode::FreeEnds => None,
    };
    // Sets are bit masks. `cheapest[set * cities + last]` is infinite if no allowed way exists.
    let mut cheapest = vec![f64::INFINITY; cities << cities];
    for city in 0..cities {
        if start.is_none_or(|start| start == city) {
            cheapest[(1 << city) * cities + city] = 0.0;
        }
    }
    for set in 1usize..1 << cities {
        if !set.is_power_of_two() && start.is_none_or(|start| set & (1 << start) != 0) {
            for last in members(set) {
                cheapest[set * cities + last] = cheapest_way(costs, &cheapest, set, last).0;
            }
        }
    }

    let mut set = (1 << cities) - 1;
    let mut last = match endpoints {
        EndpointMode::FixedStartAndEnd { end, .. } => end,
        _ => {
            let total = |last: usize| {
                let way_back = match endpoints {
                    EndpointMode::RoundTrip => costs.cost(last, 0),
                    _ => 0.0,
                };
                cheapest[set * cities + last] + way_back
            };
            (0..cities)
                .filter(|&city| start != Some(city))
                .min_by(|&a, &b| total(a).total_cmp(&total(b)))
                .expect("there are at least 2 cities")
        }
    };
    let mut order = vec![last];
    while order.len() < cities {
        let before = cheapest_way(costs, &cheapest, set, last).1;
        set ^= 1 << last;
        last = before;
        order.push(last);
    }
    order.reverse();
    order
}

/// The cost of the cheapest way to visit all of `set` and end in `last`, and the city it visits
/// just before `last`. `set` holds at least 2 cities.
#[inline]
fn cheapest_way<C: Costs>(costs: &C, cheapest: &[f64], set: usize, last: usize) -> (f64, usize) {
    let cities = costs.cities();
    let rest = set ^ (1 << last);
    let mut best = (f64::INFINITY, last);
    for before in members(rest) {
        let cost = cheapest[rest * cities + before] + costs.cost(before, last);
        if cost < best.0 {
            best = (cost, before);
        }
    }
    best
}

fn members(mut set: usize) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if set == 0 {
            return None;
        }
        let city = set.trailing_zeros() as usize;
        set &= set - 1;
        Some(city)
    })
}
