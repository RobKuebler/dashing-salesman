use super::cases::Random;
use crate::tour::{Exchange, Tour};

/// Fails unless every way to look at the tour agrees with `cities`.
fn check(tour: &Tour, cities: &[u32]) {
    let count = cities.len();
    assert_eq!(tour.order(), cities);
    for (position, &city) in cities.iter().enumerate() {
        assert_eq!(tour.position(city), position as u32, "{cities:?}");
        assert_eq!(tour.city_at(position as u32), city, "{cities:?}");
        assert_eq!(tour.next(city), cities[(position + 1) % count]);
        assert_eq!(tour.prev(city), cities[(position + count - 1) % count]);
    }
}

type Edge = (u32, u32);

fn edge(a: u32, b: u32) -> Edge {
    (a.min(b), a.max(b))
}

fn sorted_edges(cities: &[u32]) -> Vec<Edge> {
    let mut edges: Vec<_> = (0..cities.len())
        .map(|i| edge(cities[i], cities[(i + 1) % cities.len()]))
        .collect();
    edges.sort_unstable();
    edges
}

/// Whether the edges form one tour through all cities, found by walking along them.
fn is_one_tour(edges: &[Edge], cities: usize) -> bool {
    let mut left = edges.to_vec();
    let mut city = 0;
    for _ in 0..cities {
        let Some(i) = left.iter().position(|&(a, b)| a == city || b == city) else {
            return false;
        };
        let (a, b) = left.swap_remove(i);
        city = if a == city { b } else { a };
    }
    city == 0 && left.is_empty()
}

/// Two to four edges at random places, with their ends joined at random. Also returns the positions of
/// the edges, and the ends: the first two get joined, then the next two, and so on.
pub(super) fn random_exchange(
    random: &mut Random,
    cities: usize,
) -> (Exchange, Vec<u32>, Vec<usize>) {
    let edges = 2 + random.whole(3) as usize;
    let mut positions: Vec<u32> = Vec::new();
    while positions.len() < edges {
        let position = random.whole(cities) as u32;
        if !positions.contains(&position) {
            positions.push(position);
        }
    }
    positions.sort_unstable();
    let mut ends: Vec<_> = (0..2 * edges).collect();
    for i in (1..ends.len()).rev() {
        ends.swap(i, random.whole(i + 1) as usize);
    }
    let mut joined = vec![0; 2 * edges];
    for pair in ends.chunks_exact(2) {
        joined[pair[0]] = pair[1] as u8;
        joined[pair[1]] = pair[0] as u8;
    }
    (Exchange::new(&positions, &joined), positions, ends)
}

/// Applies random moves of 2 to 4 edges, many of them with stretches of a single city or around the
/// end of the array, and takes them all back.
#[test]
fn exchanges_exactly_the_given_edges_and_takes_them_back() {
    let mut random = Random(1);
    for cities in 5..=30 {
        for _ in 0..40 {
            let start: Vec<_> = (0..cities as u32).rev().collect();
            let mut tour = Tour::new(start.clone());
            let mut history = vec![start];
            while history.len() < 20 {
                let before = history.last().unwrap();
                let (exchange, positions, ends) = random_exchange(&mut random, cities);

                let city = |end: usize| before[(positions[end / 2] as usize + end % 2) % cities];
                let mut expected = sorted_edges(before);
                for i in 0..positions.len() {
                    let removed = edge(city(2 * i), city(2 * i + 1));
                    expected.swap_remove(expected.iter().position(|&e| e == removed).unwrap());
                }
                for pair in ends.chunks_exact(2) {
                    expected.push(edge(city(pair[0]), city(pair[1])));
                }
                expected.sort_unstable();

                assert_eq!(
                    exchange.makes_one_tour(),
                    is_one_tour(&expected, cities),
                    "{before:?}, {exchange:?}"
                );
                if !exchange.makes_one_tour() {
                    continue;
                }
                tour.apply(&exchange);
                let after = tour.order().to_vec();
                assert_eq!(sorted_edges(&after), expected, "{before:?}, {exchange:?}");
                check(&tour, &after);
                history.push(after);
            }
            // Moves that were kept cannot be taken back.
            let kept = random.whole(history.len()) as usize;
            for _ in kept + 1..history.len() {
                history.pop();
                assert!(tour.undo().is_some());
                check(&tour, history.last().unwrap());
            }
            tour.keep();
            assert!(tour.undo().is_none());
            check(&tour, history.last().unwrap());
        }
    }
}
