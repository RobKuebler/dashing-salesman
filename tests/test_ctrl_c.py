import signal
import sys
import sysconfig
import threading
import time

import pytest

import dashing_salesman as ds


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
        ds._wait_for_ctrl_c()
    assert time.monotonic() - raised_at[0] < 1


@pytest.mark.skipif(
    not sysconfig.get_config_var("Py_GIL_DISABLED"), reason="needs free-threaded Python"
)
def test_free_threaded_python_stays_free_threaded():
    assert not sys._is_gil_enabled()
