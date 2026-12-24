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


@pytest.mark.parametrize("threads", [1, 2, 3, 10**6, None])
def test_solves_large_round_trips_on_any_number_of_threads(threads):
    xy = np.random.default_rng(0).random((10_000, 2))
    trip = ds.Instance.from_coordinates(xy).solve(1, threads=threads)
    assert np.array_equal(np.sort(trip.order), np.arange(10_000))
    steps = xy[trip.order] - xy[np.roll(trip.order, -1)]
    assert trip.cost == pytest.approx(np.hypot(*steps.T).sum())


@pytest.mark.parametrize("ends", [{"start": 7, "end": 3}, {"start": 7}, {}])
def test_solves_large_paths_on_several_threads(ends):
    xy = np.random.default_rng(0).random((10_000, 2))
    trip = ds.Instance.from_coordinates(xy, path=True, **ends).solve(1, threads=3)
    assert np.array_equal(np.sort(trip.order), np.arange(10_000))
    assert trip.order[0] == ends.get("start", trip.order[0])
    assert trip.order[-1] == ends.get("end", trip.order[-1])
    steps = np.diff(xy[trip.order], axis=0)
    assert trip.cost == pytest.approx(np.hypot(*steps.T).sum())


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


def test_solves_round_trips_with_coordinates_and_matrices():
    # 200 cities on a circle, in random order. The way around it is the only optimum.
    angle = np.random.default_rng(0).permutation(200) * 2 * np.pi / 200
    xy = 100 * np.column_stack([np.cos(angle), np.sin(angle)])
    costs = np.hypot(*(xy[:, None] - xy).T)
    around = 200 * costs[costs > 0].min()
    for instance in [ds.Instance.from_coordinates(xy), ds.Instance.from_matrix(costs)]:
        start = time.monotonic()
        trip = instance.solve(time_budget=0.5)
        assert 0.5 <= time.monotonic() - start < 1.5
        assert sorted(trip.order) == list(range(200))
        assert trip.order[0] == 0 and trip.order[1] < trip.order[-1]
        assert trip.cost == pytest.approx(around)


@pytest.mark.parametrize(
    ("ends", "steps"),
    [
        # From 60 back to 0, up to 199, and back to 150.
        ({"start": 60, "end": 150}, 60 + 199 + 49),
        ({"start": 199, "end": 0}, 199),
        ({"start": 60}, 60 + 199),
        ({}, 199),
    ],
)
def test_solves_paths_with_coordinates_and_matrices(ends, steps):
    # 200 cities in random order on a line. place[i] is where city i is, and city[i] is who is at i.
    place = np.random.default_rng(0).permutation(200)
    city = np.argsort(place)
    xy = np.column_stack([3 * place, 4 * place])
    costs = 5 * np.abs(place[:, None] - place)
    ends = {name: city[i] for name, i in ends.items()}
    for instance in [
        ds.Instance.from_coordinates(xy, path=True, **ends),
        ds.Instance.from_matrix(costs, path=True, **ends),
    ]:
        start = time.monotonic()
        trip = instance.solve(time_budget=0.5)
        assert 0.5 <= time.monotonic() - start < 1.5
        assert sorted(trip.order) == list(range(200))
        assert trip.order[0] == ends.get("start", min(city[0], city[199]))
        assert "end" not in ends or trip.order[-1] == ends["end"]
        assert trip.cost == 5 * steps


def test_solves_asymmetric_round_trips():
    # 200 cities in random order on a one-way circle. The way around it is the only optimum.
    place = np.random.default_rng(0).permutation(200)
    steps = (place - place[:, None]) % 200
    # Entering a city also costs a share of its own, which every tour has to pay.
    share = np.random.default_rng(1).integers(0, 10_000, 200)
    costs = steps + share
    before = costs.copy()
    start = time.monotonic()
    trip = ds.Instance.from_matrix(costs).solve(time_budget=1)
    assert 1 <= time.monotonic() - start < 3
    assert trip.order.tolist() == np.argsort(place)[(place[0] + np.arange(200)) % 200].tolist()
    assert trip.cost == 200 + share.sum()
    assert np.array_equal(costs, before)


def test_solves_asymmetric_round_trips_that_are_nearly_symmetric():
    # 200 cities on a circle, in random order. Going around it the other way costs 1% more.
    place = np.random.default_rng(0).permutation(200)
    steps = (place - place[:, None]) % 200
    costs = np.where(steps <= 100, 100 * steps, 101 * (200 - steps))
    before = costs.copy()
    instance = ds.Instance.from_matrix(costs)
    assert not instance.symmetric
    start = time.monotonic()
    trip = instance.solve(time_budget=1)
    assert 1 <= time.monotonic() - start < 3
    assert trip.order.tolist() == np.argsort(place)[(place[0] + np.arange(200)) % 200].tolist()
    assert trip.cost == 200 * 100
    assert np.array_equal(costs, before)


def test_solves_asymmetric_round_trips_that_service_times_hide():
    # 200 cities in random order on a circle. Entering one also costs its service time.
    angle = np.random.default_rng(0).permutation(200) * 2 * np.pi / 200
    xy = 100 * np.column_stack([np.cos(angle), np.sin(angle)])
    distances = np.hypot(*(xy[:, None] - xy).T)
    service = np.random.default_rng(1).integers(0, 10_000, 200)
    instance = ds.Instance.from_matrix(distances + service)
    assert not instance.symmetric
    trip = instance.solve(time_budget=1)
    assert sorted(trip.order) == list(range(200))
    around = 200 * distances[distances > 0].min()
    assert trip.cost - service.sum() == pytest.approx(around)


def test_asymmetric_round_trips_take_longer_if_the_time_is_too_short():
    costs = np.random.default_rng(0).random((100, 100))
    trip = ds.Instance.from_matrix(costs).solve(time_budget=0)
    assert sorted(trip.order) == list(range(100))
    assert trip.order[0] == 0
    assert trip.cost == pytest.approx(costs[trip.order, np.roll(trip.order, -1)].sum())


ASYMMETRIC_PATHS = pytest.mark.parametrize("ends", [{}, {"start": 3}, {"start": 3, "end": 0}])


@ASYMMETRIC_PATHS
def test_solves_asymmetric_paths(ends):
    # From each city, one other is much cheaper to reach. That leads around a circle, in random order.
    # Entering a city also costs a share of its own. City 0 comes right before city 3, and entering city 3
    # is the dearest.
    order = np.random.default_rng(0).permutation(np.arange(1, 200))
    order = np.roll(order, -np.flatnonzero(order == 3)[0])
    order = np.append(order, 0)
    place = np.argsort(order)
    steps = np.where((place - place[:, None]) % 200 == 1, 1, 10)
    share = np.random.default_rng(1).integers(0, 10_000, 200)
    share[3] = 10_000
    costs = steps + share
    before = costs.copy()
    start = time.monotonic()
    trip = ds.Instance.from_matrix(costs, path=True, **ends).solve(time_budget=1)
    assert 1 <= time.monotonic() - start < 3
    assert trip.order.tolist() == order.tolist()
    assert trip.cost == 199 + share.sum() - share[3]
    assert np.array_equal(costs, before)


@ASYMMETRIC_PATHS
def test_solves_asymmetric_paths_that_are_nearly_symmetric(ends):
    # 200 cities in random order on a line. Going back costs 1% more. City 3 is at the beginning and city
    # 0 at the end.
    order = np.append(3, np.random.default_rng(0).permutation(np.setdiff1d(np.arange(200), [0, 3])))
    order = np.append(order, 0)
    place = np.argsort(order)
    steps = place - place[:, None]
    costs = np.where(steps > 0, 100 * steps, -101 * steps)
    instance = ds.Instance.from_matrix(costs, path=True, **ends)
    assert not instance.symmetric
    trip = instance.solve(time_budget=1)
    assert trip.order.tolist() == order.tolist()
    assert trip.cost == 199 * 100


@ASYMMETRIC_PATHS
def test_asymmetric_paths_take_longer_if_the_time_is_too_short(ends):
    costs = np.random.default_rng(0).random((100, 100))
    trip = ds.Instance.from_matrix(costs, path=True, **ends).solve(time_budget=0)
    assert sorted(trip.order) == list(range(100))
    assert trip.order[0] == ends.get("start", trip.order[0])
    assert trip.order[-1] == ends.get("end", trip.order[-1])
    assert trip.cost == pytest.approx(costs[trip.order[:-1], trip.order[1:]].sum())
