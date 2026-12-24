import signal
import threading
import time

import numpy as np
import pytest

import dashing_salesman as ds

SQUARE = [[0, 0], [3, 4], [0, 4], [3, 0]]
METHODS = ["swap", "two_opt"]


@pytest.mark.parametrize("method", METHODS)
@pytest.mark.parametrize("move", ["best", "first"])
@pytest.mark.parametrize(
    "order",
    [[0, 1, 2, 3], (0, 1, 2, 3), np.arange(4, dtype=np.uint8), np.arange(4, dtype=">i8")],
)
def test_improves_any_order_of_whole_numbers(method, move, order):
    instance = ds.Instance.from_coordinates(SQUARE)
    trip = getattr(instance, method)(order, move=move)
    assert isinstance(trip.order, np.ndarray)
    assert trip.order.tolist() == [0, 2, 1, 3]
    assert trip.cost == 14


@pytest.mark.parametrize("method", METHODS)
@pytest.mark.parametrize("ends", [{}, {"path": True}, {"path": True, "start": 0}])
def test_takes_1_city(method, ends):
    trip = getattr(ds.Instance.from_coordinates([[1, 2]], **ends), method)([0])
    assert trip.order.tolist() == [0]
    assert trip.cost == 0


def test_two_opt_reverses_up_to_a_free_end():
    line = ds.Instance.from_coordinates([[x, 0] for x in range(5)], path=True, start=0)
    assert line.two_opt([0, 4, 3, 2, 1]).order.tolist() == [0, 1, 2, 3, 4]


@pytest.mark.parametrize("method", METHODS)
@pytest.mark.parametrize(
    ("order", "error", "message"),
    [
        ([0, 1, 2], ValueError, "^city 3 is missing from order$"),
        ([], ValueError, "^city 0 is missing from order$"),
        ([0, 1, 2, 2], ValueError, "^city 2 appears twice in order$"),
        ([0, 1, 2, 4], ValueError, "order contains city 4"),
        ([0, 1, 2, -1], ValueError, "a city in order is -1, which is out of range"),
        ([0, 1, 2, 2**70], ValueError, "a city in order is .*, which is out of range"),
        ([[0, 1], [2, 3]], ValueError, r"the shape is \[2, 2\]"),
        # NumPy before 1.24 accepts the uneven rows, and the cities are refused instead.
        ([[0, 1], [2]], (ValueError, TypeError), "^order: .*inhomogeneous|^a city in order: 'list'"),
        (3, ValueError, "the shape is"),
        ([0.0, 1.0, 2.0, 3.0], TypeError, "order must hold whole numbers, but holds float64"),
        (["0", "1", "2", "3"], TypeError, "order must hold whole numbers"),
        ([0, 1, 2, None], TypeError, "a city in order"),
    ],
)
def test_rejects_wrong_orders(method, order, error, message):
    with pytest.raises(error, match=message):
        getattr(ds.Instance.from_coordinates(SQUARE), method)(order)


@pytest.mark.parametrize("method", METHODS)
def test_rejects_orders_with_the_wrong_ends(method):
    instance = ds.Instance.from_coordinates(SQUARE, path=True, start=1, end=2)
    with pytest.raises(ValueError, match="begins at city 0, but the path's start is city 1"):
        getattr(instance, method)([0, 1, 3, 2])
    with pytest.raises(ValueError, match="ends at city 3, but the path's end is city 2"):
        getattr(instance, method)([1, 0, 2, 3])


@pytest.mark.parametrize("method", METHODS)
def test_rejects_unknown_moves(method):
    swap_or_two_opt = getattr(ds.Instance.from_coordinates(SQUARE), method)
    with pytest.raises(ValueError, match='move is "worst", but must be "best" or "first"'):
        swap_or_two_opt([0, 1, 2, 3], move="worst")
    with pytest.raises(TypeError, match="move"):
        swap_or_two_opt([0, 1, 2, 3], move=1)


@pytest.mark.parametrize("method", METHODS)
def test_ctrl_c_interrupts_promptly(method):
    # Large enough to run for far longer than the timer.
    cities = 30_000
    xy = np.random.default_rng(0).random((cities, 2))
    instance = ds.Instance.from_coordinates(xy)
    # Python leaves Ctrl-C ignored if its parent did, like a shell's background jobs.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    raised_at = []

    def press_ctrl_c():
        raised_at.append(time.monotonic())
        signal.raise_signal(signal.SIGINT)

    timer = threading.Timer(0.3, press_ctrl_c)
    timer.start()
    with pytest.raises(KeyboardInterrupt):
        getattr(instance, method)(np.arange(cities))
    assert time.monotonic() - raised_at[0] < 1
