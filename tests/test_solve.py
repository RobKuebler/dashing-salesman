import time

import numpy as np
import pytest

import dashing_salesman as ds

# A one-way circle: every step to the next city costs 1, everything else 10.
CIRCLE = np.full((14, 14), 10.0)
CIRCLE[np.arange(14), (np.arange(14) + 1) % 14] = 1


def test_returns_a_numpy_array_and_a_float():
    trip = ds.Instance.from_matrix(CIRCLE).solve(time_budget=1)
    assert isinstance(trip.order, np.ndarray)
    assert trip.order.dtype == np.int64
    assert type(trip.cost) is float


@pytest.mark.parametrize(
    ("ends", "first", "cost"),
    [
        ({}, 0, 14),
        ({"path": True, "start": 3, "end": 2}, 3, 13),
        ({"path": True, "start": 5}, 5, 13),
        ({"path": True}, None, 13),
    ],
)
def test_finds_the_optimum_at_once_in_every_endpoint_mode(ends, first, cost):
    instance = ds.Instance.from_matrix(CIRCLE, **ends)
    start = time.monotonic()
    trip = instance.solve(time_budget=60)
    assert time.monotonic() - start < 1
    if first is None:
        first = trip.order[0]
    assert trip.order.tolist() == [(first + i) % 14 for i in range(14)]
    assert trip.cost == cost


def test_symmetric_results_come_in_the_promised_direction():
    xy = [[0, 0], [9, 0], [1, 0], [5, 0]]
    assert ds.Instance.from_coordinates(xy).solve(1).order[1] == 1
    assert ds.Instance.from_coordinates(xy, path=True).solve(1).order.tolist() == [0, 2, 3, 1]


def test_accepts_seed_and_threads():
    instance = ds.Instance.from_matrix(CIRCLE)
    assert instance.solve(time_budget=0.5, seed=np.int64(7), threads=2).cost == 14
    assert instance.solve(1, seed=2**64 - 1, threads=None).cost == 14


def test_needs_a_time_budget():
    with pytest.raises(TypeError, match="time_budget"):
        ds.Instance.from_matrix(CIRCLE).solve()


@pytest.mark.parametrize(
    ("arguments", "message"),
    [
        ({"time_budget": -1}, "time_budget is -1, but must be"),
        ({"time_budget": float("nan")}, "time_budget is NaN"),
        ({"time_budget": float("inf")}, "time_budget is inf"),
        ({"time_budget": 10**400}, "time_budget is .*, which is out of range"),
        ({"seed": -1}, "seed is -1, which is out of range"),
        ({"threads": 0}, "threads is 0, but must be at least 1"),
        ({"threads": -2}, "threads is -2, which is out of range"),
    ],
)
def test_rejects_impossible_arguments(arguments, message):
    with pytest.raises(ValueError, match=message):
        ds.Instance.from_matrix(CIRCLE).solve(**{"time_budget": 1, **arguments})


@pytest.mark.parametrize("argument", ["time_budget", "seed", "threads"])
def test_names_arguments_of_the_wrong_type(argument):
    with pytest.raises(TypeError, match=argument):
        ds.Instance.from_matrix(CIRCLE).solve(**{"time_budget": 1, argument: "1"})


def test_more_than_14_cities_have_to_wait():
    with pytest.raises(ValueError, match="more than 14 cities yet, and there are 15"):
        ds.Instance.from_matrix(np.ones((15, 15))).solve(time_budget=1)
