use super::cases::{Random, for_each_permutation};
use crate::one_tree::{Edge, OneTree};

fn costs_of_all_tours(cities: usize, cost: impl Fn(usize, usize) -> f64) -> Vec<(Vec<usize>, f64)> {
    let mut tours = Vec::new();
    for_each_permutation(&mut (0..cities).collect(), 1, &mut |order| {
        let steps = (0..cities).map(|place| cost(order[place], order[(place + 1) % cities]));
        tours.push((order.to_vec(), steps.sum()));
    });
    tours
}

#[test]
fn never_loses_a_better_symmetric_tour() {
    never_loses_a_better_tour::<true>();
}

#[test]
fn never_loses_a_better_asymmetric_tour() {
    never_loses_a_better_tour::<false>();
}

/// With any prices, however bad, and for tours that have to contain some edges and must not contain
/// others. In asymmetric instances, each edge has a direction.
fn never_loses_a_better_tour<const SYMMETRIC: bool>() {
    let (mut excluded, mut required, mut bounds) = (0, 0, 0);
    for seed in 0..3_000 {
        let random = &mut Random(seed);
        let cities = 4 + random.whole(4) as usize;
        let ties = random.whole(2) == 0.0;
        let mut costs = vec![vec![0.0; cities]; cities];
        for (a, b) in (0..cities).flat_map(|a| (0..a).map(move |b| (a, b))) {
            costs[a][b] = if ties {
                random.whole(5)
            } else {
                random.up_to(10.0)
            };
            costs[b][a] = match (SYMMETRIC, ties) {
                (true, _) => costs[a][b],
                (false, true) => random.whole(5),
                (false, false) => random.up_to(10.0),
            };
        }
        let size = [0.0, 1.0, 5.0, 100.0][random.whole(4) as usize];
        let kinds = if SYMMETRIC { 1 } else { 2 };
        let prices: Vec<_> = (0..kinds * cities)
            .map(|_| random.up_to(2.0 * size) - size)
            .collect();

        let all = costs_of_all_tours(cities, |a, b| costs[a][b]);
        // One tour always stays possible.
        let kept = &all[random.whole(all.len()) as usize].0;
        let contains = |order: &[usize], [a, b]: [u32; 2]| {
            let place = order.iter().position(|&city| city == a as usize).unwrap();
            let after = order[(place + 1) % cities];
            let before = order[(place + cities - 1) % cities];
            after == b as usize || SYMMETRIC && before == b as usize
        };
        let mut edges = Vec::new();
        let pairs = (0..cities as u32).flat_map(|a| (0..cities as u32).map(move |b| (a, b)));
        for (a, b) in pairs.filter(|&(a, b)| b < a || !SYMMETRIC && a != b) {
            let keep = contains(kept, [a, b]);
            if keep || random.whole(5) > 0.0 {
                edges.push(Edge {
                    number: edges.len() as u32,
                    ends: [a, b],
                    cost: costs[a as usize][b as usize],
                    required: keep && random.whole(4) == 0.0,
                    seen: 0,
                    detour: 0.0,
                });
            }
        }
        let before = edges.clone();
        let allowed = |order: &[usize], edges: &[Edge]| {
            let has = |edge: &&Edge| contains(order, edge.ends);
            let count = edges.iter().filter(has).count();
            count == cities
                && edges
                    .iter()
                    .filter(|edge| edge.required)
                    .all(|edge| has(&edge))
        };
        let tours = all.iter().filter(|(order, _)| allowed(order, &before));
        let tours: Vec<_> = tours.collect();
        let costs = tours.iter().map(|(_, cost)| *cost);
        let cheapest = costs.fold(f64::INFINITY, f64::min);

        let mut tree = OneTree::<SYMMETRIC>::new(cities);
        tree.load(&edges);
        let bound = tree.build(&edges, &prices).expect("there is a tour");
        assert!(bound <= cheapest, "seed {seed}: {bound} > {cheapest}");
        bounds += usize::from(bound > 0.99 * cheapest);

        // Only tours up to this cost matter.
        let goal = cheapest + random.up_to(4.0);
        let slack = goal - bound;
        let changed = tree.settle(&mut edges, |old_key| old_key + slack + 1e-9);
        for (order, cost) in tours {
            let lost = *cost <= goal && !allowed(order, &edges);
            assert!(
                !lost,
                "seed {seed}: lost {order:?} with cost {cost}, goal {goal}"
            );
        }
        let count = |edges: &[Edge]| edges.iter().filter(|edge| edge.required).count();
        let (fewer, more) = (before.len() - edges.len(), count(&edges) - count(&before));
        assert_eq!(changed, fewer + more, "seed {seed}");
        excluded += fewer;
        required += more;
    }
    // Otherwise this test would say nothing.
    let seen = [excluded, required, bounds];
    assert!(seen.iter().all(|&count| count > 100), "{seen:?}");
}
