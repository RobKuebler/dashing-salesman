// quick_benchmark.py adds this to the tests of both versions. One run measures one case, so that the peak memory is its
// own. The instances are built here without the solver's random numbers, so that both versions get the same ones.
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::asymmetric::{Choice, Ends};
use crate::branch_and_bound::Until;
use crate::costs::AnyCosts;
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Instance, Metric};

#[test]
#[ignore = "a measurement"]
fn quick_benchmark() {
    let var = |name| std::env::var(name).unwrap();
    let (case, cities, kicks) = (var("CASE"), var("CITIES"), var("KICKS"));
    let (cities, kicks): (usize, u64) = (cities.parse().unwrap(), kicks.parse().unwrap());
    let text = std::fs::read_to_string(var("FILE")).unwrap();
    let xy: Vec<[f64; 2]> = text
        .lines()
        .skip_while(|line| !line.starts_with("NODE_COORD"))
        .skip(1)
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .take_while(|city| city.len() == 3)
        .map(|city| [city[1].parse().unwrap(), city[2].parse().unwrap()])
        .collect();
    let step = xy.len().div_ceil(cities);
    let xy: Vec<_> = xy.into_iter().step_by(step).collect();

    let go = AtomicBool::new(false);
    let mode = EndpointMode::RoundTrip;
    let instance = if case == "symmetric" || case == "asymmetric" {
        let n = xy.len();
        let cost = |a: usize, b: usize| {
            let distance = (xy[a][0] - xy[b][0]).hypot(xy[a][1] - xy[b][1]).round();
            if case == "symmetric" {
                return distance;
            }
            // Each direction dearer by its own share of up to 30%. That tries both searches.
            let mixed = ((a * n + b) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
            (distance * (1.0 + 0.3 * mixed as f64 / (1 << 24) as f64)).floor()
        };
        let costs = (0..n).flat_map(|a| (0..n).map(move |b| (a, b)));
        Instance::from_matrix(costs.map(|(a, b)| cost(a, b)).collect(), mode)
    } else {
        Instance::from_coordinates(xy, Metric::Rounded, mode)
    };
    let instance = instance.unwrap();
    if let AnyCosts::Asymmetric(costs) = &instance.costs {
        let ends = Ends::new(costs, EndpointMode::RoundTrip);
        let choice = Choice::new(costs, &ends, costs, &mut Watch::new(Limit::Kicks(0), &go));
        assert!(
            matches!(choice, Ok(Choice::Both(_))),
            "the matrix no longer tries both searches"
        );
    }

    let search = |kicks| {
        let trip = instance.search(Limit::Kicks(kicks), 1, Some(1), &go);
        trip.unwrap()
    };
    // The answer says whether two versions did the same work: the same tour, bound or cost.
    let mut answer = DefaultHasher::new();
    let (value, setup) = match case.as_str() {
        "lower_bound" => {
            let began = Instant::now();
            let bound = instance.lower_bound(&go).unwrap();
            let took = began.elapsed().as_secs_f64();
            bound.to_bits().hash(&mut answer);
            (took, 0.0)
        }
        "exact" => {
            // solve_exact() takes its first tour by the clock, so this takes one after fixed kicks.
            let began = Instant::now();
            let start = search(kicks);
            let until = Until {
                began: Instant::now(),
                budget: Duration::from_secs(120),
                parts: usize::MAX,
            };
            let result = instance.prove_optimal(start, until, &go).unwrap();
            let took = began.elapsed().as_secs_f64();
            result.order.hash(&mut answer);
            // An infinite time says that there is no proof. The other cases still get their table.
            let proven = result.proven_optimal;
            (if proven { took } else { f64::INFINITY }, 0.0)
        }
        _ => {
            let began = Instant::now();
            search(0);
            let setup = began.elapsed().as_secs_f64();
            let began = Instant::now();
            search(kicks).order.hash(&mut answer);
            let per_kick = (began.elapsed().as_secs_f64() - setup) / kicks as f64;
            (1e6 * per_kick, setup)
        }
    };

    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let peak: u64 = peak
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    println!(
        "RESULT {value} {setup} {} {:016x}",
        peak / 1000,
        answer.finish()
    );
}
