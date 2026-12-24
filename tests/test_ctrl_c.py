import signal
import sys
import sysconfig
import threading
import time

import numpy as np
import pytest

import dashing_salesman as ds


@pytest.mark.parametrize(
    ("cities", "path", "method", "arguments"),
    [
        # Trying every initial city of this many takes hours.
        (20_000, False, "nearest_city", ["all"]),
        (1_000, False, "solve", [3600]),
        (1_000, True, "solve", [3600]),
        # On several threads, if there are several cores.
        (10_000, False, "solve", [3600]),
        (10_000, True, "solve", [3600]),
        # Still builds the starting tour when Ctrl-C comes.
        (500_000, False, "solve", [3600]),
        # Proving anything about this many takes hours.
        (200, False, "solve_exact", []),
        (100_000, False, "lower_bound", []),
        (100_000, True, "lower_bound", []),
    ],
)
def test_ctrl_c_interrupts_promptly(cities, path, method, arguments):
    xy = np.random.default_rng(0).random((cities, 2))
    instance = ds.Instance.from_coordinates(xy, path=path)
    check_ctrl_c_interrupts(instance, method, arguments)


# Ctrl-C comes while solve and lower_bound still calculate prices.
@pytest.mark.parametrize(("method", "arguments"), [("solve", [3600]), ("lower_bound", [])])
def test_ctrl_c_interrupts_work_on_an_asymmetric_matrix(method, arguments):
    costs = np.random.default_rng(0).random((3_000, 3_000))
    check_ctrl_c_interrupts(ds.Instance.from_matrix(costs), method, arguments)


def check_ctrl_c_interrupts(instance, method, arguments):
    # Python leaves Ctrl-C ignored if its parent did, like a shell's background jobs.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    # The timer can only fire if the call has released the GIL.
    raised_at = []

    def press_ctrl_c():
        raised_at.append(time.monotonic())
        signal.raise_signal(signal.SIGINT)

    timer = threading.Timer(0.3, press_ctrl_c)
    timer.start()
    with pytest.raises(KeyboardInterrupt):
        getattr(instance, method)(*arguments)
    assert time.monotonic() - raised_at[0] < 1


@pytest.mark.skipif(
    not sysconfig.get_config_var("Py_GIL_DISABLED"), reason="needs free-threaded Python"
)
def test_free_threaded_python_stays_free_threaded():
    assert not sys._is_gil_enabled()
