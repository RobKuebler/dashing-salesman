//! Measurements for tuning, run by hand on TSPLIB files. They are not checks, and `cargo test`
//! leaves them out. `DASHING_SALESMAN_FILES` names the files, separated by spaces.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::city_prices::city_prices;
use crate::costs::{Costs, with_costs};
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Instance, Metric};

static GO: AtomicBool = AtomicBool::new(false);

/// About 10 s for 10,000 cities, but over a minute if there are long edges, because every local kick
/// then follows a route kick. Those count neither here nor in the kicks per second.
const KICKS: u64 = 200_000;

fn for_each_file(measure: impl Fn(&str, &Instance)) {
    let files = std::env::var("DASHING_SALESMAN_FILES").expect("DASHING_SALESMAN_FILES is set");
    for file in files.split_whitespace() {
        let text = std::fs::read_to_string(file).expect(file);
        let metric = if text.contains("CEIL_2D") {
            Metric::RoundedUp
        } else {
            Metric::Rounded
        };
        let cities = text
            .lines()
            .skip_while(|line| !line.starts_with("NODE_COORD_SECTION"))
            .skip(1)
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .take_while(|city| city.len() == 3)
            .map(|city| [city[1].parse().expect(file), city[2].parse().expect(file)]);
        let instance =
            Instance::from_coordinates(cities.collect(), metric, EndpointMode::RoundTrip);
        measure(file, &instance.expect(file));
    }
}

/// Prints the kicks per second without setup and first local search, and the cost after 10 s.
/// Nothing else may run at the same time.
#[test]
#[ignore = "a measurement"]
fn measure_speed() {
    for_each_file(|file, instance| {
        let time = |kicks| {
            let began = Instant::now();
            instance
                .search(Limit::Kicks(kicks), 1, Some(1), &GO)
                .unwrap();
            began.elapsed().as_secs_f64()
        };
        let setup = time(0);
        let kicks = time(KICKS) - setup;
        let trip = instance.solve(Duration::from_secs(10), 1, Some(1), &GO);
        println!(
            "{file}: {:.0} kicks per second, setup and first local search {setup:.3} s, cost {} \
             after 10 s",
            KICKS as f64 / kicks,
            trip.unwrap().cost
        );
    });
}

/// Prints how much of the time budget the prices take. It should be at most 20%, unless preparing
/// the graph alone takes longer. Nothing else may run at the same time.
#[test]
#[ignore = "a measurement"]
fn measure_prices() {
    for_each_file(|file, instance| {
        with_costs!(&instance.costs, costs => {
            let xy = costs.coordinates().unwrap();
            for budget in [1, 10].map(Duration::from_secs) {
                let began = Instant::now();
                let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
                city_prices(costs, xy, watch).unwrap();
                let share = began.elapsed().div_duration_f64(budget);
                println!("{file}: {:.1}% of {budget:?}", 100.0 * share);
            }
        });
    });
}

/// Prints the cost after about 1 s and 10 s worth of kicks for three seeds. It does not depend on
/// the clock, so other programs may run.
#[test]
#[ignore = "a measurement"]
fn measure_cost() {
    for_each_file(|file, instance| {
        for kicks in [KICKS / 10, KICKS] {
            let cost = |seed| {
                let trip = instance.search(Limit::Kicks(kicks), seed, Some(1), &GO);
                trip.unwrap().cost
            };
            println!("{file}: {:?} after {kicks} kicks", [1, 2, 3].map(cost));
        }
    });
}
