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

/// With any prices, however bad, and for tours that have to contain some edges and must not contain
/// others.
#[test]
fn never_loses_a_better_tour() {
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
            costs[b][a] = costs[a][b];
        }
        let size = [0.0, 1.0, 5.0, 100.0][random.whole(4) as usize];
        let prices: Vec<_> = (0..cities)
            .map(|_| random.up_to(2.0 * size) - size)
            .collect();

        let all = costs_of_all_tours(cities, |a, b| costs[a][b]);
        // One tour always stays possible.
        let kept = &all[random.whole(all.len()) as usize].0;
        let contains = |order: &[usize], [a, b]: [u32; 2]| {
            let place = order.iter().position(|&city| city == a as usize).unwrap();
            let next = [
                order[(place + 1) % cities],
                order[(place + cities - 1) % cities],
            ];
            next.contains(&(b as usize))
        };
        let mut edges = Vec::new();
        for (a, b) in (0..cities as u32).flat_map(|a| (0..a).map(move |b| (a, b))) {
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

        let mut tree = OneTree::new(cities);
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
