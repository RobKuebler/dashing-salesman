import numpy as np
import pytest

import dashing_salesman as ds

METRICS = ["euclidean", "rounded", "rounded_up"]
ENDS = [{}, {"path": True, "start": 3, "end": 0}, {"path": True, "start": 3}, {"path": True}]


@pytest.mark.parametrize("metric", METRICS)
@pytest.mark.parametrize("ends", ENDS)
def test_no_tour_or_path_beats_it(metric, ends):
    xy = np.random.default_rng(0).random((14, 2)) * 1000
    instance = ds.Instance.from_coordinates(xy, metric=metric, **ends)
    bound = instance.lower_bound()
    assert type(bound) is float
    # With 14 cities, this is the optimum.
    cost = instance.solve(time_budget=1).cost
    assert 0.8 * cost < bound <= cost
    assert metric == "euclidean" or bound.is_integer()
    assert instance.lower_bound() == bound


@pytest.mark.parametrize("metric", METRICS)
@pytest.mark.parametrize("ends", [{}, {"path": True}])
def test_works_for_one_city_and_for_all_cities_in_one_place(metric, ends):
    for cities in [1, 2, 3, 100]:
        xy = np.full((cities, 2), 1.5)
        assert ds.Instance.from_coordinates(xy, metric=metric, **ends).lower_bound() == 0


def test_two_cities():
    xy = [[0, 0], [3, 4]]
    assert ds.Instance.from_coordinates(xy).lower_bound() == 10
    path = ds.Instance.from_coordinates(xy, path=True)
    assert path.lower_bound() == pytest.approx(5) and path.lower_bound() <= 5


@pytest.mark.parametrize("symmetric", [True, False])
@pytest.mark.parametrize("missing", [True, False])
@pytest.mark.parametrize("ends", ENDS)
def test_no_tour_or_path_beats_it_for_matrices(symmetric, missing, ends):
    rng = np.random.default_rng(1)
    costs = rng.integers(1, 100, (14, 14)).astype(float)
    if missing:
        costs[rng.random((14, 14)) < 0.3] = 1e9
    if symmetric:
        costs = np.maximum(costs, costs.T)
    np.fill_diagonal(costs, np.nan)
    instance = ds.Instance.from_matrix(costs, **ends)
    assert instance.symmetric == symmetric
    bound = instance.lower_bound()
    assert type(bound) is float
    # With 14 cities, this is the optimum.
    cost = instance.solve(time_budget=1).cost
    assert 0.8 * cost < bound <= cost
    assert bound.is_integer()
    assert instance.lower_bound() == bound


def test_tiny_matrices():
    assert ds.Instance.from_matrix([[5]]).lower_bound() == 0
    assert ds.Instance.from_matrix([[0, 1], [2, 0]]).lower_bound() == 3
    path = ds.Instance.from_matrix([[0, 1], [2, 0]], path=True, start=1, end=0)
    assert path.lower_bound() == 2
    assert ds.Instance.from_matrix(np.ones((3, 3))).lower_bound() == 3
