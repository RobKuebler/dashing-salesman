//! Several searches side by side, each on one or more threads, with or without taking over tours.

use std::thread;

use crate::candidates::Candidates;
use crate::city_prices::city_prices;
use crate::costs::{AnyCosts, Coordinates, Costs, Priced, Rounding};
use crate::crossover::combine_tours;
use crate::crossover::spread::{Plan, combine_tours_spread, compare};
use crate::error::Error;
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::pieces::improve_pieces;
use crate::random::Random;
use crate::search::{Cooling, Search};
use crate::trip::order_cost;
use crate::watch::Watch;

/// As in the library's pieces.rs.
const WHOLE_TOUR_SHARE: f64 = 0.25;

/// What the searches take over from each other at the end of a round.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Take {
    Nothing,
    /// The best tour that any search ever had, like fast-tsp.
    BestSoFar,
    /// The best of the tours they have now. So all can still accept worse tours while it is hot.
    BestNow,
}

#[derive(Clone, Copy)]
pub(crate) struct Way {
    pub(crate) searches: usize,
    /// For each search. With several, it cuts its tour into pieces.
    pub(crate) threads: usize,
    /// How often the searches meet. For several threads also how often they cut the tour, 5 in the library.
    pub(crate) rounds: usize,
    pub(crate) take: Take,
}

/// What to do after the first local search.
#[derive(Clone, Copy)]
pub(crate) enum How {
    Search(Way),
    Eax(Eax),
}

#[derive(Clone, Copy)]
pub(crate) enum Eax {
    /// As the library does it, on one thread.
    Library,
    Spread(Plan),
    /// Prints how both do with the same number of generations.
    Compare {
        tours: usize,
        generations: usize,
        threads: usize,
    },
}

/// Returns the best tour and how many kicks all searches made. With pieces, only one thread counts. For a spread EAX
/// these are the generations.
pub(crate) fn solve(
    instance: &Instance,
    how: How,
    watch: &mut Watch,
    seed: u64,
) -> Result<(Vec<usize>, u64), Error> {
    assert!(instance.endpoints == EndpointMode::RoundTrip);
    match &instance.costs {
        AnyCosts::Euclidean(costs) => along_curve(costs, how, watch, seed),
        AnyCosts::Rounded(costs) => along_curve(costs, how, watch, seed),
        AnyCosts::RoundedUp(costs) => along_curve(costs, how, watch, seed),
        _ => panic!("only for coordinates"),
    }
}

fn along_curve<R: Rounding>(
    costs: &Coordinates<R>,
    how: How,
    watch: &mut Watch,
    seed: u64,
) -> Result<(Vec<usize>, u64), Error> {
    let cities = along_hilbert_curve(&costs.xy);
    let (order, kicks) = solve_costs(&costs.renumbered(&cities), how, watch, seed)?;
    Ok((order.into_iter().map(|city| cities[city]).collect(), kicks))
}

/// The same without renumbering the cities. The start is the library's (find_tour in search.rs) and
/// does not depend on the seed, so all searches share it.
pub(crate) fn solve_costs<C: Costs>(
    costs: &C,
    how: How,
    watch: &mut Watch,
    seed: u64,
) -> Result<(Vec<usize>, u64), Error> {
    let greedy = |first: &[[u32; 2]], watch: &Watch| {
        greedy_edge_matching_after(costs, EndpointMode::RoundTrip, first, watch.stop)
    };
    let xy = costs.coordinates().expect("only for coordinates");
    let Some((prices, closest)) = city_prices(costs, xy, watch)? else {
        return Ok((greedy(&[], watch)?, 0));
    };
    let priced = &Priced::new(costs, prices);
    let closest = move |city| closest.of(city).collect();
    let Some(candidates) = Candidates::starting_with(priced, closest, watch)? else {
        return Ok((greedy(&[], watch)?, 0));
    };
    let start = greedy(&candidates.edges(), watch)?;
    let (search, cooling) = Search::improved(priced, &candidates, start, watch)?;
    let order = search.order();
    drop(search);
    let way = match how {
        How::Search(way) => way,
        How::Eax(eax) => return combine(priced, &candidates, order, eax, watch, &mut Random(seed)),
    };
    let mut searchers: Vec<_> = (0..way.searches as u64)
        .map(|number| Searcher::new(costs, order.clone(), Random(seed_of(seed, number))))
        .collect();
    let (watch, candidates) = (&*watch, &candidates);
    for round in 0..way.rounds {
        thread::scope(|scope| {
            let threads: Vec<_> = (searchers.iter_mut())
                .map(|searcher| {
                    scope.spawn(move || {
                        searcher.go_on(costs, priced, candidates, way, round, cooling, watch)
                    })
                })
                .collect();
            (threads.into_iter()).try_for_each(|thread| thread.join().expect("no search panics"))
        })?;
        share(&mut searchers, way.take);
    }
    let kicks = searchers.iter().map(|searcher| searcher.kicks).sum();
    let best = searchers.into_iter().map(|searcher| searcher.best);
    let best = best.min_by(|a, b| a.0.total_cmp(&b.0));
    Ok((best.expect("there is a search").1, kicks))
}

fn combine<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    eax: Eax,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<(Vec<usize>, u64), Error> {
    match eax {
        Eax::Library => Ok((combine_tours(costs, candidates, first, watch, random)?, 0)),
        Eax::Spread(plan) => combine_tours_spread(costs, candidates, first, plan, watch, random),
        Eax::Compare {
            tours,
            generations,
            threads,
        } => {
            let results = compare(
                costs,
                candidates,
                first,
                tours,
                generations,
                threads,
                watch,
                random,
            )?;
            assert!(
                !watch.time_is_up_now()?,
                "too little time for a fair comparison"
            );
            for (name, [singles, blocks]) in ["library", "spread"].into_iter().zip(results) {
                println!(
                    "{name} best {} mean {:.1} then best {} mean {:.1}",
                    singles.0, singles.1, blocks.0, blocks.1
                );
            }
            Ok((Vec::new(), 0))
        }
    }
}

/// The seed of a search. Far apart, so that runs with neighbouring seeds share no search.
pub(crate) fn seed_of(seed: u64, number: u64) -> u64 {
    seed.wrapping_add(number * 1_000_000)
}

/// Every search with a longer tour than the one to share goes on from that one.
pub(crate) fn share(searchers: &mut [Searcher], take: Take) {
    let tours = searchers.iter().map(|searcher| match take {
        Take::BestSoFar => (searcher.best.0, &searcher.best.1),
        Take::BestNow | Take::Nothing => (searcher.cost, &searcher.order),
    });
    let best = tours.min_by(|a, b| a.0.total_cmp(&b.0));
    let (cost, order) = best.expect("there is a search");
    if take == Take::Nothing || searchers.iter().all(|searcher| searcher.cost <= cost) {
        return;
    }
    let order = order.clone();
    for searcher in searchers.iter_mut().filter(|searcher| searcher.cost > cost) {
        searcher.cost = cost;
        searcher.order.clone_from(&order);
    }
}

pub(crate) struct Searcher {
    pub(crate) order: Vec<usize>,
    pub(crate) cost: f64,
    /// The best tour so far, because a search may end with a worse one than it had.
    pub(crate) best: (f64, Vec<usize>),
    kicks: u64,
    random: Random,
}

impl Searcher {
    pub(crate) fn new<C: Costs>(costs: &C, order: Vec<usize>, random: Random) -> Self {
        let cost = order_cost(costs, EndpointMode::RoundTrip, &order);
        Self {
            best: (cost, order.clone()),
            order,
            cost,
            kicks: 0,
            random,
        }
    }

    /// Searches for one round.
    fn go_on<C: Costs>(
        &mut self,
        costs: &C,
        priced: &Priced<C>,
        candidates: &Candidates,
        way: Way,
        round: usize,
        cooling: Cooling,
        watch: &Watch,
    ) -> Result<(), Error> {
        let watch = &mut Watch::new(watch.limit, watch.stop);
        // The share of the time that is left when this much of the round is over.
        let left_after = |part: f64| 1.0 - (round as f64 + part) / way.rounds as f64;
        // With several threads, first in pieces, then one thread on the whole tour, as in pieces.rs.
        if way.threads > 1 {
            let until = left_after(1.0 - WHOLE_TOUR_SHARE);
            watch.look()?;
            if watch.share_left(cooling.began, self.kicks) > until {
                let first = self.random.below(self.order.len());
                self.order.rotate_left(first);
                let (order, kicks) = improve_pieces(
                    priced,
                    candidates,
                    &self.order,
                    way.threads,
                    cooling,
                    self.kicks,
                    until,
                    watch,
                    &mut self.random,
                )?;
                self.kicks = kicks;
                self.now_at(costs, order);
            }
        }
        let until = left_after(1.0);
        watch.look()?;
        if watch.share_left(cooling.began, self.kicks) > until {
            let mut search = Search::new(priced, candidates, std::mem::take(&mut self.order));
            search.skip_local_search();
            let done = |left| left <= until;
            self.kicks = search.run(cooling, self.kicks, done, watch, &mut self.random)?;
            self.now_at(costs, search.order());
        }
        Ok(())
    }

    fn now_at<C: Costs>(&mut self, costs: &C, order: Vec<usize>) {
        self.cost = order_cost(costs, EndpointMode::RoundTrip, &order);
        self.order = order;
        if self.cost <= self.best.0 {
            self.best = (self.cost, self.order.clone());
        }
    }
}
