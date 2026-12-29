//! Ticket 09: the library's `solve` on one file, in every endpoint mode.
//!
//!     [SWITCHES] paths FILE.tsp|FILE.mat tour|fixed|start|free BUDGET SEED OUT [THREADS]
//!
//! `fixed` leads from the first to the last city, `start` begins at the first one, as in gate.py. The library of this
//! branch reads the switches from the environment. Without any, it searches as the one on `main` does. Round trips
//! with coordinates only know the last two:
//!
//! - `TSP_COMBINE_MS=X`: paths and matrices combine tours (EAX) from X ms per city on
//! - `TSP_ROUTE=1`: matrices get route kicks
//! - `TSP_AIM=1`: half of the kicks on matrices begin at badly placed cities
//! - `TSP_RENUMBER=1`: matrices get renumbered along a greedy tour
//! - `TSP_TOURS=X`: X times as many tours to combine
//! - `TSP_LOG=1`: prints how the first population gets on, and how many edges are long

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
        "tour" => EndpointMode::RoundTrip,
        "fixed" => EndpointMode::FixedStartAndEnd {
            start: 0,
            end: cities - 1,
        },
        "start" => EndpointMode::FixedStart { start: 0 },
        "free" => EndpointMode::FreeEnds,
        other => panic!("{other} is not tour, fixed, start or free"),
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
    let budget = Duration::from_secs_f64(budget.parse().unwrap());
    let seed = seed.parse().unwrap();
    let threads = threads.first().map_or(1, |count| count.parse().unwrap());
    let began = Instant::now();
    let trip = (instance.solve(budget, seed, Some(threads), &AtomicBool::new(false))).unwrap();
    let wall = began.elapsed().as_secs_f64();
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = (status.lines()).find(|line| line.starts_with("VmHWM"));
    // measure.py keeps lines that begin with "n=" or "diag ".
    let peak = peak.unwrap().replace(['\t', ' '], "");
    eprintln!(
        "n={} cost={} wall={wall:.3} {peak}",
        trip.order.len(),
        trip.cost
    );
    let order: Vec<_> = trip.order.iter().map(ToString::to_string).collect();
    std::fs::write(out, order.join(" ")).unwrap();
}
