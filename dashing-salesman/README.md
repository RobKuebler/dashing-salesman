<p align="center">
  <img src="https://raw.githubusercontent.com/RobKuebler/dashing-salesman/main/docs/_static/logo.png" width="180" alt="Dashing Salesman logo: a salesman in a blue suit running with a briefcase">
</p>

# Dashing Salesman

A traveling salesman solver. It finds very good tours within a time budget, and can prove a tour optimal on small instances.

**[Documentation](https://dashing-salesman.readthedocs.io)**: the guide, performance and limits. The Rust API reference is on [docs.rs](https://docs.rs/dashing-salesman).

A tour is a round trip that visits every city once. A path visits every city once and does not return.

```bash
cargo add dashing-salesman
```

It needs Rust 1.85 or newer. There is also a [Python package](https://pypi.org/project/dashing-salesman/).

<p align="center">
  <a href="https://dashing-salesman.readthedocs.io/en/latest/germany.html#by-car"><img src="https://raw.githubusercontent.com/RobKuebler/dashing-salesman/main/docs/_static/germany-roads.png" width="300" alt="A tour by car through 10,743 German municipalities"></a><br>
  One tour by car through all German municipalities that a car can reach, 10,743 of them. Roads © OpenStreetMap contributors. <a href="https://dashing-salesman.readthedocs.io/en/latest/germany.html#by-car">Zoom into it in the docs.</a>
</p>

## How good is it?

With 1 second on a four-core laptop. Numbers are percent longer than the reference tour, so lower is better. They are for the current main branch, which is newer than release 1.0.0.

| Instance | Cities | dashing-salesman | LKH | linkern | fast-tsp |
|---|---:|---:|---:|---:|---:|
| Integrated circuit (xmc10150) | 10,150 | **0.17** | 0.49 | 0.66 | 0.43 |
| Clustered cities (C10k.0) | 10,000 | **0.34** | 3.81 | 2.12 | 6.98 |
| Germany by road, asymmetric | 10,743 | **0.81** | no tour | no tour | 5.53 |

Given much more time, LKH and GA-EAX are sometimes ahead. [All benchmarks, with their setup](https://dashing-salesman.readthedocs.io/en/latest/performance.html).

## A first instance

An instance is a set of cities, the cost of travelling between each pair, and which ends of the trip are prescribed.

```rust
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use dashing_salesman::{EndpointMode, Error, Instance, Metric};

fn main() -> Result<(), Error> {
    let cities = vec![[0.0, 0.0], [3.0, 4.0], [0.0, 4.0], [3.0, 0.0]];
    let instance = Instance::from_coordinates(cities, Metric::Euclidean, EndpointMode::RoundTrip)?;

    let stop = AtomicBool::new(false);
    // Time budget, seed, threads (`None` chooses), stop flag.
    let trip = instance.solve(Duration::from_secs(1), 0, None, &stop)?;
    assert_eq!(trip.order, [0, 2, 1, 3]); // city numbers from 0; the first one is not repeated
    assert_eq!(trip.cost, 14.0);
    Ok(())
}
```

Each method that searches takes a stop flag, which another thread can set to end the call. With up to 14 cities, `solve` returns at once. Otherwise it uses the whole time budget.

## Coordinates or a matrix

Use **coordinates** if the cost is the straight-line distance in the plane. Latitude and longitude are not coordinates in the plane: project them first, or calculate a matrix.

Use a **matrix** for everything else, such as road distances or travel times. It is one `Vec<f64>`, row by row: with `n` cities, the cost from `a` to `b` is at `a * n + b`. It may be asymmetric. Costs must be finite, so enter a large one for a missing connection.

## Paths, proofs and bounds

```rust
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use dashing_salesman::{EndpointMode, Error, Instance};

fn main() -> Result<(), Error> {
    #[rustfmt::skip]
    let costs = vec![
        0.0, 2.0, 9.0, 4.0,
        2.0, 0.0, 3.0, 8.0,
        9.0, 3.0, 0.0, 5.0,
        4.0, 8.0, 5.0, 0.0,
    ];
    // Also `FixedStart { start }` and `RoundTrip`.
    let ends = EndpointMode::FixedStartAndEnd { start: 0, end: 3 };
    let instance = Instance::from_matrix(costs, ends)?;
    let stop = AtomicBool::new(false);

    let result = instance.solve_exact(Some(Duration::from_secs(10)), &stop)?;
    assert_eq!(result.order, [0, 1, 2, 3]);
    assert_eq!(result.cost, 10.0);
    assert!(result.proven_optimal);

    // A cost that no path can beat, to judge large instances.
    assert!(instance.lower_bound(&stop)? <= result.cost);
    Ok(())
}
```

`EndpointMode::FreeEnds` leaves both ends of a path free. `solve_exact` is meant for small instances.

There are also simple heuristics to compare with: `nearest_city`, `cheapest_insertion`, `regret_insertion`, `greedy_edge_matching`, `swap` and `two_opt`. See [docs.rs](https://docs.rs/dashing-salesman).

## More

The [repository's README](https://github.com/RobKuebler/dashing-salesman#readme) has benchmarks, limits and where other solvers are better.

## Licence

MIT or Apache-2.0, at your choice.
