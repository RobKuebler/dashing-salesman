<p align="center">
  <img src="https://raw.githubusercontent.com/RobKuebler/dashing-salesman/main/docs/_static/logo.png" width="180" alt="Dashing Salesman logo: a salesman in a blue suit running with a briefcase">
</p>

# Dashing Salesman

A traveling salesman solver written in Rust and used from Python. It finds very good tours within a time budget, and can prove a tour optimal on small instances.

A tour is a round trip that visits every city once. A path visits every city once and does not return.

**[Documentation](https://dashing-salesman.readthedocs.io)**: the guide, the API reference, performance and limits.

## What it does for you

- **Paths as well as tours.** Fix the start and end, only the start, or neither, with an argument. You don't need to add a dummy city.
- **Asymmetric costs.** Pass the matrix. The library detects that A to B and B to A differ.
- **One call for a good tour.** `solve` takes a time budget and needs no tuning.
- **A measure of quality.** `lower_bound` gives a cost that no tour can beat, so you can see how far yours could be from the optimum.
- **Large instances.** Given coordinates, it works up to about 1 million cities.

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

## Install

```bash
pip install dashing-salesman
```

It needs Python 3.11 or newer and NumPy. For Rust, run `cargo add dashing-salesman` (Rust 1.85 or newer).

## A first instance

An instance is a set of cities, the cost of travelling between each pair, and which ends of the trip are prescribed.

```python
import numpy as np
import dashing_salesman as ds

xy = 1000 * np.random.default_rng(0).random((200, 2))  # one row per city: x, y
instance = ds.Instance.from_coordinates(xy)

trip = instance.solve(time_budget=1)  # seconds
print(trip.cost)
print(trip.order)  # city numbers from 0; the first one is not repeated at the end
```

With up to 14 cities, `solve` returns at once. Otherwise it uses the whole time budget. If the budget is too short to build any tour, it takes longer.

## Rust

```rust
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use dashing_salesman::{EndpointMode, Instance, Metric};

let cities = vec![[0.0, 0.0], [3.0, 4.0], [0.0, 4.0], [3.0, 0.0]];
let instance = Instance::from_coordinates(cities, Metric::Euclidean, EndpointMode::RoundTrip)?;
let trip = instance.solve(Duration::from_secs(1), 0, None, &AtomicBool::new(false))?;
assert_eq!(trip.order, [0, 2, 1, 3]);
assert_eq!(trip.cost, 14.0);
```

The methods are the same as in Python. A matrix is one `Vec<f64>`, row by row. Each method that searches takes a stop flag, which another thread can set to end the call. See [docs.rs](https://docs.rs/dashing-salesman).

## Licence

MIT or Apache-2.0, at your choice.
