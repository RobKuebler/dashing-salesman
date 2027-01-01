//! Tickets 11 and 12: the library's `solve` on one file, so that two versions of it can be compared.
//!
//!     lib-run FILE.tsp|FILE.mat tour|bound|fixed|start|free BUDGET SEED OUT [THREADS]
//!
//! `bound` prints the lower bound of the round trip and solves nothing. `fixed` leads from the first to the last city, `start` begins at the first one, as in gate.py.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use dashing_salesman::{EndpointMode, Instance, Metric};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, mode, budget, seed, out, threads @ ..] = &args[..] else {
        panic!("wrong arguments, see the top of main.rs");
    };
    let text = std::fs::read_to_string(file).unwrap();
    let ends = |cities: usize| match mode.as_str() {
        "tour" | "bound" => EndpointMode::RoundTrip,
        "fixed" => EndpointMode::FixedStartAndEnd {
            start: 0,
            end: cities - 1,
        },
        "start" => EndpointMode::FixedStart { start: 0 },
        "free" => EndpointMode::FreeEnds,
        other => panic!("{other} is not tour, bound, fixed, start or free"),
    };
    let instance = if file.ends_with(".mat") {
        // "N S" or "N A", then the rows.
        let mut words = text.split_whitespace();
        let cities: usize = words.next().unwrap().parse().unwrap();
        let costs = words.skip(1).take(cities * cities);
        let costs = costs.map(|cost| cost.parse().unwrap()).collect();
        Instance::from_matrix(costs, ends(cities))
    } else {
        let metric = if text.contains("CEIL_2D") {
            Metric::RoundedUp
        } else {
            Metric::Rounded
        };
        let xy: Vec<[f64; 2]> = (text.lines())
            .skip_while(|line| !line.starts_with("NODE_COORD"))
            .skip(1)
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .take_while(|parts| parts.len() == 3)
            .map(|parts| [parts[1].parse().unwrap(), parts[2].parse().unwrap()])
            .collect();
        let ends = ends(xy.len());
        Instance::from_coordinates(xy, metric, ends)
    };
    let instance = instance.unwrap();
    eprintln!("read"); // germany_compare.py times the parsing with this
    if mode == "bound" {
        let bound = instance.lower_bound(&AtomicBool::new(false)).unwrap();
        eprintln!("bound={bound}");
        return;
    }
    let budget = Duration::from_secs_f64(budget.parse().unwrap());
    let seed = seed.parse().unwrap();
    let threads = threads.first().map_or(1, |count| count.parse().unwrap());
    let began = Instant::now();
    let trip = (instance.solve(budget, seed, Some(threads), &AtomicBool::new(false))).unwrap();
    let wall = began.elapsed().as_secs_f64();
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = (status.lines()).find(|line| line.starts_with("VmHWM"));
    // measure.py keeps lines that begin with "n=".
    let peak = peak.unwrap().replace(['\t', ' '], "");
    eprintln!(
        "n={} cost={} wall={wall:.3} {peak}",
        trip.order.len(),
        trip.cost
    );
    let order: Vec<_> = trip.order.iter().map(ToString::to_string).collect();
    std::fs::write(out, order.join(" ")).unwrap();
}
