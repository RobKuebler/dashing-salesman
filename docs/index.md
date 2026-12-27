# Dashing Salesman

A traveling salesman solver written in Rust and used from Python. It finds very good tours within a time budget, and can prove a tour optimal on small instances.

A tour is a round trip that visits every city once. A path visits every city once and does not return.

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
- [How `solve` works](solve/index.md): the ideas behind it, with pictures
- [Performance and limits](performance.md): how good and how fast it is
- [API reference](api.rst): every class and method

For Rust, the reference is on [docs.rs](https://docs.rs/dashing-salesman).

```{toctree}
:hidden:

guide
germany
solve/index
performance
api
```
