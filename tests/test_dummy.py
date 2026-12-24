import signal
import sys
import sysconfig
import threading
import time

import numpy as np
import pytest

import dashing_salesman as ds


def test_takes_and_returns_numpy_arrays():
    positions = ds.dummy(np.array([2.5, -1.0, 7.0, 0.0]), seconds=0)
    assert isinstance(positions, np.ndarray)
    assert positions.dtype == np.int64
    assert positions.tolist() == [1, 3, 0, 2]


def test_reads_arrays_that_are_not_contiguous():
    values = np.array([[2.5, 9.0], [-1.0, 9.0], [7.0, 9.0], [0.0, 9.0]])
    assert ds.dummy(values[:, 0], seconds=0).tolist() == [1, 3, 0, 2]


@pytest.mark.parametrize("seconds", [-1, float("nan"), float("inf")])
def test_rejects_impossible_durations(seconds):
    with pytest.raises(ValueError, match="seconds"):
        ds.dummy(np.array([1.0]), seconds=seconds)


def test_ctrl_c_interrupts_promptly():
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
        ds.dummy(np.array([1.0]), seconds=5)
    assert time.monotonic() - raised_at[0] < 1


@pytest.mark.skipif(
    not sysconfig.get_config_var("Py_GIL_DISABLED"), reason="needs free-threaded Python"
)
def test_free_threaded_python_stays_free_threaded():
    assert not sys._is_gil_enabled()
