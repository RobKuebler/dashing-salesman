use super::cases::{Case, Random, for_each_case};
use crate::costs::{Costs, with_costs};
use crate::kd_tree::KdTree;

/// Below the city's own x or y, or at least as large: `[x, y]`.
const QUADRANTS: [[bool; 2]; 4] = [[false, false], [false, true], [true, false], [true, true]];

fn coordinates(case: &Case) -> Option<&[[f64; 2]]> {
    with_costs!(&case.instance.costs, costs => costs.coordinates())
}

/// Compares every possible search with checking all pairs, by the costs in the case's metric.
/// Which of several equally near cities is found does not matter.
fn check(tree: &KdTree, case: &Case, xy: &[[f64; 2]], left: &[usize]) {
    let name = &case.name;
    for city in 0..xy.len() {
        for quadrant in QUADRANTS.map(Some).into_iter().chain([None]) {
            let fits = |other: usize| {
                let side = [0, 1].map(|axis| xy[other][axis] >= xy[city][axis]);
                other != city && left.contains(&other) && quadrant.is_none_or(|q| q == side)
            };
            let mut costs: Vec<_> = (0..xy.len())
                .filter(|&other| fits(other))
                .map(|other| case.costs[city][other])
                .collect();
            costs.sort_by(f64::total_cmp);
            for count in [1, 2, 8, xy.len()] {
                let found = tree.nearest(city, count, quadrant);
                let expected = &costs[..count.min(costs.len())];
                let found_costs: Vec<_> = found.iter().map(|&b| case.costs[city][b]).collect();
                assert_eq!(found_costs, expected, "{name}: {city}, {quadrant:?}");
                let mut distinct = found.clone();
                distinct.sort_unstable();
                distinct.dedup();
                assert_eq!(distinct.len(), found.len(), "{name}: {city}, {quadrant:?}");
                assert!(found.into_iter().all(fits), "{name}: {city}, {quadrant:?}");
            }
        }
    }
}

#[test]
fn finds_the_same_as_checking_all_pairs() {
    let test = |case: &Case| {
        if let Some(xy) = coordinates(case) {
            check(&KdTree::new(xy), case, xy, &Vec::from_iter(0..xy.len()));
        }
    };
    for_each_case(1..=3, test);
    for_each_case(40..=40, test);
}

#[test]
fn finds_only_cities_that_were_not_removed() {
    for_each_case(30..=30, |case| {
        let Some(xy) = coordinates(case) else { return };
        let mut random = Random(7);
        let mut tree = KdTree::new(xy);
        let mut left: Vec<_> = (0..xy.len()).collect();
        while !left.is_empty() {
            for _ in 0..6 {
                tree.remove(left.swap_remove(random.whole(left.len()) as usize));
            }
            check(&tree, case, xy, &left);
        }
    });
}

/// This takes minutes instead of a moment if a search in one quadrant looks into boxes that only
/// touch the city's own x or y.
#[test]
fn searches_quadrants_fast_on_a_line_along_an_axis() {
    const CITIES: usize = 50_000;
    for axis in 0..2 {
        let mut xy = vec![[1.5; 2]; CITIES];
        for (city, position) in xy.iter_mut().enumerate() {
            position[axis] = city as f64;
        }
        let tree = KdTree::new(&xy);
        for city in 2..CITIES - 2 {
            for quadrant in QUADRANTS {
                let expected = match (quadrant[axis], quadrant[1 - axis]) {
                    (_, false) => vec![],
                    (false, true) => vec![city - 1, city - 2],
                    (true, true) => vec![city + 1, city + 2],
                };
                assert_eq!(tree.nearest(city, 2, Some(quadrant)), expected);
            }
        }
    }
}
