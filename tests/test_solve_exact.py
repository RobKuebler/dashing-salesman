import math
import time

import numpy as np
import pytest

import dashing_salesman as ds


def circle(cities):
    """Cities on a circle, in random order. The way around it is the only optimum."""
    angle = np.random.default_rng(0).permutation(cities) * 2 * np.pi / cities
    return 100 * np.column_stack([np.cos(angle), np.sin(angle)])


@pytest.mark.parametrize("arguments", [{}, {"time_budget": None}, {"time_budget": 60}])
def test_proves_a_tour_with_whole_costs(arguments):
    costs = np.abs(np.arange(20)[:, None] - np.arange(20))
    result = ds.Instance.from_matrix(costs).solve_exact(**arguments)
    assert isinstance(result.order, np.ndarray) and result.order.dtype == np.int64
    assert sorted(result.order) == list(range(20))
    assert result.order[0] == 0 and result.order[1] < result.order[-1]
    assert type(result.cost) is float and type(result.lower_bound) is float
    assert result.cost == result.lower_bound == 38
    assert result.gap_percent == 0
    assert result.proven_optimal is True


def test_proves_fractional_costs_up_to_a_billionth():
    xy = circle(30)
    costs = np.hypot(*(xy[:, None] - xy).T)
    around = 30 * costs[costs > 0].min()
    for instance in [ds.Instance.from_coordinates(xy), ds.Instance.from_matrix(costs)]:
        result = instance.solve_exact()
        assert result.proven_optimal
        assert result.cost == pytest.approx(around)
        assert (1 - 2e-9) * result.cost < result.lower_bound <= result.cost
        assert 0 <= result.gap_percent < 2e-7


@pytest.mark.parametrize("metric", ["euclidean", "rounded", "rounded_up"])
def test_agrees_with_solve_on_small_instances(metric):
    for seed in range(5):
        xy = np.random.default_rng(seed).random((12, 2)) * 100
        instance = ds.Instance.from_coordinates(xy, metric=metric)
        result = instance.solve_exact()
        # With up to 14 cities, this is the optimum.
        assert result.cost == pytest.approx(instance.solve(1).cost, rel=1e-9)
        assert result.proven_optimal


ENDS = [
    {},
    {"path": True},
    {"path": True, "start": 3},
    {"path": True, "start": 3, "end": 0},
]


@pytest.mark.parametrize("ends", ENDS)
@pytest.mark.parametrize("symmetric", [True, False])
def test_agrees_with_solve_in_every_endpoint_mode(symmetric, ends):
    costs = np.random.default_rng(1).integers(1000, size=(12, 12))
    if symmetric:
        costs += costs.T
    instance = ds.Instance.from_matrix(costs, **ends)
    assert instance.symmetric == symmetric
    result = instance.solve_exact()
    # With up to 14 cities, this is the optimum.
    assert result.cost == result.lower_bound == instance.solve(1).cost
    assert result.proven_optimal and result.gap_percent == 0
    assert sorted(result.order) == list(range(12))
    steps = list(zip(result.order[:-1], result.order[1:]))
    if not ends:
        steps.append((result.order[-1], result.order[0]))
    assert result.cost == sum(costs[a, b] for a, b in steps)
    assert result.order[0] == ends.get("start", result.order[0])
    assert result.order[-1] == ends.get("end", result.order[-1])


@pytest.mark.parametrize("cities", [1, 2, 3, 4])
def test_tiny_asymmetric_instances_and_paths(cities):
    costs = [[0, 1, 9, 9], [9, 0, 1, 9], [9, 9, 0, 1], [1, 9, 9, 0]]
    costs = np.array(costs)[:cities, :cities]
    way_back = {1: 0, 2: 9, 3: 9, 4: 1}[cities]
    last = cities - 1
    for ends, cost in [
        ({}, last + way_back),
        ({"path": True}, last),
        ({"path": True, "start": 0}, last),
        ({"path": True, "start": 0, "end": last}, last),
    ]:
        result = ds.Instance.from_matrix(costs, **ends).solve_exact()
        assert result.cost == result.lower_bound == cost
        assert result.proven_optimal and result.gap_percent == 0


def test_returns_a_bound_and_the_gap_if_the_time_runs_out():
    xy = np.random.default_rng(0).random((1000, 2))  # 200 cities can be done in time on a fast machine
    instance = ds.Instance.from_coordinates(xy)
    start = time.monotonic()
    result = instance.solve_exact(time_budget=0.5)
    assert time.monotonic() - start < 3
    assert result.proven_optimal is False
    assert 0 < result.lower_bound < result.cost
    gap = 100 * (result.cost - result.lower_bound) / result.lower_bound
    assert result.gap_percent == pytest.approx(gap)


def test_all_cities_in_one_place():
    free = ds.Instance.from_coordinates(np.zeros((50, 2))).solve_exact()
    assert (free.cost, free.lower_bound, free.gap_percent) == (0, 0, 0)
    assert free.proven_optimal


@pytest.mark.parametrize(("cities", "cost"), [(1, 0), (2, 10), (3, 12), (4, 14)])
def test_tiny_instances(cities, cost):
    xy = [[0, 0], [3, 4], [3, 0], [0, 4]][:cities]
    for metric in ["euclidean", "rounded", "rounded_up"]:
        result = ds.Instance.from_coordinates(xy, metric=metric).solve_exact()
        assert result.cost == cost
        assert result.proven_optimal
        assert math.isclose(result.lower_bound, cost, rel_tol=2e-9)


@pytest.mark.parametrize(
    ("time_budget", "error", "message"),
    [
        (-1, ValueError, "time_budget is -1, but must be"),
        (float("nan"), ValueError, "time_budget is NaN"),
        (float("inf"), ValueError, "time_budget is inf"),
        (10**400, ValueError, "time_budget is .*, which is out of range"),
        ("1", TypeError, "time_budget"),
    ],
)
def test_rejects_impossible_time_budgets(time_budget, error, message):
    with pytest.raises(error, match=message):
        ds.Instance.from_matrix(np.ones((3, 3))).solve_exact(time_budget)
