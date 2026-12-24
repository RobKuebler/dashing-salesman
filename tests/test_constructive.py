import numpy as np
import pytest

import dashing_salesman as ds

# Cities on a line, at 0, 1, 3 and 6.
LINE = [[0, 0], [1, 0], [3, 0], [6, 0]]

METHODS = ["nearest_city", "cheapest_insertion", "regret_insertion"]


@pytest.mark.parametrize("method", METHODS)
def test_returns_a_trip(method):
    trip = getattr(ds.Instance.from_coordinates(LINE, path=True), method)()
    assert trip.order.dtype == np.int64
    assert trip.order.tolist() == [0, 1, 2, 3]
    assert trip.cost == 6


@pytest.mark.parametrize("method", METHODS)
def test_takes_an_initial_city_or_all(method):
    build = getattr(ds.Instance.from_coordinates(LINE, path=True), method)
    assert build(initial_city=np.int64(3)).cost == 6
    assert build(initial_city="all").cost == 6


@pytest.mark.parametrize("method", METHODS)
@pytest.mark.parametrize(
    ("ends", "initial_city", "error", "message"),
    [
        ({}, 4, ValueError, "initial_city is 4, but the cities are numbered 0 to 3"),
        ({}, -1, ValueError, "initial_city is -1, which is out of range"),
        ({}, "every", ValueError, 'initial_city is "every", but must be a city number or "all"'),
        ({}, 1.5, TypeError, "initial_city"),
        ({"path": True, "start": 1}, 1, ValueError, "when the start is fixed"),
        ({"path": True, "start": 1, "end": 2}, "all", ValueError, "when the start is fixed"),
    ],
)
def test_rejects_wrong_initial_cities(method, ends, initial_city, error, message):
    instance = ds.Instance.from_coordinates(LINE, **ends)
    with pytest.raises(error, match=message):
        getattr(instance, method)(initial_city=initial_city)


def test_k():
    instance = ds.Instance.from_coordinates(LINE)
    assert instance.regret_insertion(3).cost == instance.regret_insertion(k=10**6).cost == 12
    for k, error, message in [
        (1, ValueError, "k is 1, but must be at least 2"),
        (-2, ValueError, "k is -2, which is out of range"),
        (2.0, TypeError, "k"),
    ]:
        with pytest.raises(error, match=message):
            instance.regret_insertion(k=k)
