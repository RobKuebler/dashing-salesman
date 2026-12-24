import numpy as np
import pytest

import dashing_salesman as ds

LINE = [[0, 0], [1, 0], [2.5, 0], [9, 0]]


@pytest.mark.parametrize(
    ("ends", "order", "cost"),
    [
        ({}, [0, 1, 2, 3], 18),
        ({"path": True, "start": 0, "end": 2}, [0, 1, 3, 2], 15.5),
        ({"path": True, "start": 1}, [1, 0, 2, 3], 10),
        ({"path": True}, [0, 1, 2, 3], 9),
    ],
)
def test_takes_the_cheapest_edge_that_fits_in_every_endpoint_mode(ends, order, cost):
    distances = np.abs(np.subtract.outer(*[np.array(LINE)[:, 0]] * 2))
    for instance in [
        ds.Instance.from_coordinates(LINE, **ends),
        ds.Instance.from_matrix(distances, **ends),
    ]:
        trip = instance.greedy_edge_matching()
        assert trip.order.tolist() == order
        assert trip.cost == cost


def test_follows_the_direction_of_asymmetric_costs():
    circle = np.full((20, 20), 10.0)
    circle[np.arange(20), np.arange(20) - 1] = 1
    trip = ds.Instance.from_matrix(circle).greedy_edge_matching()
    assert trip.order.tolist() == [0, *range(19, 0, -1)]
    assert trip.cost == 20


@pytest.mark.parametrize("metric", ["euclidean", "rounded", "rounded_up"])
def test_visits_every_city_of_a_large_instance(metric):
    xy = np.random.default_rng(0).random((20_000, 2)) * 1000
    trip = ds.Instance.from_coordinates(xy, metric).greedy_edge_matching()
    assert sorted(trip.order.tolist()) == list(range(20_000))
