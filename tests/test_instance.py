from fractions import Fraction

import numpy as np
import pytest

import dashing_salesman as ds

SQUARE = [[0, 0], [3, 4], [0, 4], [3, 0]]


@pytest.mark.parametrize(
    "xy",
    [
        SQUARE,
        np.array(SQUARE, dtype=np.int8),
        np.array(SQUARE, dtype=np.float32),
        np.array(SQUARE, dtype=">f8"),
        np.array(SQUARE, dtype=np.float64, order="F"),
        np.array([[x, 9, y] for x, y in SQUARE], dtype=np.float64)[:, ::2],
        [[Fraction(x), y] for x, y in SQUARE],
    ],
)
def test_takes_anything_numpy_can_convert(xy):
    trip = ds.Instance.from_coordinates(xy).solve(time_budget=1)
    assert trip.order.tolist() == [0, 2, 1, 3]
    assert trip.cost == 14


def test_reads_costs_from_row_to_column():
    costs = np.array([[0, 1, 9], [9, 0, 1], [1, 9, 0]])
    for given in [costs, np.asfortranarray(costs, dtype=float), costs.tolist()]:
        trip = ds.Instance.from_matrix(given).solve(time_budget=1)
        assert trip.order.tolist() == [0, 1, 2]
        assert trip.cost == 3


def test_copies_its_input():
    costs = np.array([[0.0, 1.0], [2.0, 0.0]])
    xy = np.array([[0.0, 0.0], [0.0, 1.0]])
    from_matrix = ds.Instance.from_matrix(costs)
    from_coordinates = ds.Instance.from_coordinates(xy)
    costs[:] = 7
    xy[:] = 7
    assert from_matrix.solve(time_budget=1).cost == 3
    assert from_coordinates.solve(time_budget=1).cost == 2


def test_metrics():
    def cost(**metric):
        return ds.Instance.from_coordinates([[0, 0], [1, 1]], path=True, **metric).solve(1).cost

    assert cost() == cost(metric="euclidean") == 2**0.5
    assert cost(metric="rounded") == 1
    assert cost(metric="rounded_up") == 2


def test_symmetric():
    assert ds.Instance.from_coordinates(SQUARE).symmetric
    assert ds.Instance.from_matrix([[np.nan, 1], [1, np.inf]]).symmetric
    assert not ds.Instance.from_matrix([[0, 1], [2, 0]]).symmetric


@pytest.mark.parametrize(
    ("xy", "message"),
    [
        ([], "at least 1 city"),
        (np.empty((0, 2)), "at least 1 city"),
        ([1, 2], r"one row per city with its x and y, but the shape is \[2\]"),
        ([[1, 2, 3]], r"the shape is \[1, 3\]"),
        (None, "the shape is"),
        ([[1, 2], [3]], "^xy: .*inhomogeneous"),
        ([[0, 0], [0, np.nan]], "^y of city 1 is NaN$"),
        ([[0, 0], [np.inf, 0]], "^x of city 1 is inf$"),
        ([[0, 0], [1e200, 0]], "total would overflow"),
        ([[0, 0], [10**400, 0]], "^xy: int too large"),
    ],
)
def test_rejects_wrong_coordinates(xy, message):
    with pytest.raises(ValueError, match=message):
        ds.Instance.from_coordinates(xy)


@pytest.mark.parametrize(
    ("costs", "message"),
    [
        ([], "at least 1 city"),
        (np.empty((0, 0)), "at least 1 city"),
        (np.ones((2, 8)), r"square matrix, but the shape is \[2, 8\]"),
        ([[0, np.nan], [1, 0]], "^cost from city 0 to city 1 is NaN$"),
        ([[0, 1], [np.inf, 0]], "^cost from city 1 to city 0 is inf. For a missing connection"),
        ([[0, 1], [-2, 0]], "^cost from city 1 to city 0 is -2, but costs must not be negative$"),
        ([[0, 1], [1e308, 0]], "total would overflow"),
    ],
)
def test_rejects_wrong_matrices(costs, message):
    with pytest.raises(ValueError, match=message):
        ds.Instance.from_matrix(costs)


@pytest.mark.parametrize(
    ("ends", "message"),
    [
        ({"start": 0}, "path=True"),
        ({"end": 0}, "path=True"),
        ({"path": True, "end": 0}, "pass the city as start and reverse .* transpose"),
        ({"path": True, "start": 1, "end": 1}, "start and end are both 1"),
        ({"path": True, "start": 4}, "start is 4, but the cities are numbered 0 to 3"),
        ({"path": True, "start": 0, "end": 4}, "end is 4, but the cities are numbered 0 to 3"),
        ({"path": True, "start": -1}, "start is -1, which is out of range"),
        ({"path": True, "start": 0, "end": 2**70}, "end is .*, which is out of range"),
    ],
)
def test_rejects_wrong_ends(ends, message):
    with pytest.raises(ValueError, match=message):
        ds.Instance.from_coordinates(SQUARE, **ends)
    with pytest.raises(ValueError, match=message):
        ds.Instance.from_matrix(np.ones((4, 4)), **ends)


def test_rejects_unknown_metrics():
    with pytest.raises(ValueError, match='metric is "manhattan", but must be "euclidean"'):
        ds.Instance.from_coordinates(SQUARE, metric="manhattan")


@pytest.mark.parametrize(
    ("arguments", "message"),
    [
        ({"xy": object()}, "xy"),
        ({"metric": 1}, "metric"),
        ({"path": 1}, "path"),
        ({"path": True, "start": 1.5}, "start"),
        ({"path": True, "start": 0, "end": "1"}, "end"),
    ],
)
def test_names_arguments_of_the_wrong_type(arguments, message):
    with pytest.raises(TypeError, match=message):
        ds.Instance.from_coordinates(**{"xy": SQUARE, **arguments})
