// time_per_kick.sh adds this to the tests of both versions.
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use crate::watch::Limit;
use crate::{EndpointMode, Instance, Metric};

#[test]
#[ignore = "a measurement"]
fn time_per_kick() {
    let kicks: u64 = std::env::var("KICKS").unwrap().parse().unwrap();
    let go = AtomicBool::new(false);
    for file in std::env::var("FILES").unwrap().split_whitespace() {
        let text = std::fs::read_to_string(file).unwrap();
        let cities = text.lines().skip_while(|line| !line.starts_with("NODE_COORD"));
        let xy: Vec<[f64; 2]> = cities
            .skip(1)
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .take_while(|city| city.len() == 3)
            .map(|city| [city[1].parse().unwrap(), city[2].parse().unwrap()])
            .collect();
        let some: Vec<_> = xy.iter().step_by(xy.len().div_ceil(3_500)).collect();
        let cost = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]).round();
        let costs = some.iter().flat_map(|a| some.iter().map(|b| cost(a, b)));
        let costs = costs.collect();
        let mode = EndpointMode::RoundTrip;
        for (kind, instance) in [
            ("coordinates", Instance::from_coordinates(xy.clone(), Metric::Rounded, mode)),
            ("matrix", Instance::from_matrix(costs, mode)),
        ] {
            let instance = instance.unwrap();
            let time = |kicks| {
                let began = Instant::now();
                let trip = instance.search(Limit::Kicks(kicks), 1, Some(1), &go).unwrap();
                let mut hash = DefaultHasher::new();
                trip.order.hash(&mut hash);
                (began.elapsed().as_secs_f64(), hash.finish())
            };
            let (setup, (all, tour)) = (time(0).0, time(kicks));
            let name = file.rsplit('/').next().unwrap();
            let per_kick = 1e6 * (all - setup) / kicks as f64;
            println!("TIME {name} {kind} {tour:016x} {per_kick:.3}");
        }
    }
}
