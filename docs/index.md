# Dashing Salesman

A traveling salesman solver written in Rust and used from Python. It finds very good tours within a time budget, and can prove a tour optimal on small instances.

[GitHub](https://github.com/RobKuebler/dashing-salesman) · [PyPI](https://pypi.org/project/dashing-salesman/) · [crates.io](https://crates.io/crates/dashing-salesman)

A tour is a round trip that visits every city once. A path visits every city once and does not return.

## What it does for you

- **Paths as well as tours.** Fix the start and end, only the start, or neither, with an argument. You don't need to add a dummy city.
- **Asymmetric costs.** Pass the matrix. The library detects that A to B and B to A differ.
- **One call for a good tour.** `solve` takes a time budget and needs no tuning.
- **A measure of quality.** `lower_bound` gives a cost that no tour can beat, so you can see how far yours could be from the optimum.
- **Large instances.** Given coordinates, it works up to about 1 million cities.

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

## Where to go next

- [Guide](guide.md): input, paths and the methods
- [Example](germany.md): a tour through 3,076 places in Germany
- [Europe on a map](europe.md): a tour through 10,030 places, to zoom into
- [Germany by car](germany-roads.md): all 10,743 municipalities along real roads
- [How `solve` works](solve/index.md): the ideas behind it, with pictures
- [Performance and limits](performance.md): how good and how fast it is
- [API reference](api.rst): every class and method

For Rust, the reference is on [docs.rs](https://docs.rs/dashing-salesman).

```{toctree}
:hidden:

guide
germany
europe
germany-roads
solve/index
performance
api
```
