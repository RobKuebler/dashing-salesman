use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use std::{panic, thread};

use pyo3::prelude::*;

/// How long Ctrl-C may go unnoticed.
const SIGNAL_CHECK_INTERVAL: Duration = Duration::from_millis(50);

/// Runs `work` on a worker thread while this thread waits with the GIL
/// released. On Ctrl-C it sets the stop flag, waits for `work` to end and
/// returns the `KeyboardInterrupt`.
///
/// Python only delivers signals to its main thread, so calls from any other
/// thread cannot be interrupted.
fn interruptible<T: Send>(
    py: Python<'_>,
    work: impl FnOnce(&AtomicBool) -> T + Send,
) -> PyResult<T> {
    let stop = AtomicBool::new(false);
    py.detach(|| {
        thread::scope(|scope| {
            let (running, finished) = channel::<()>();
            let worker = scope.spawn(|| {
                // Dropped when the work ends, also by a panic, which wakes the waiting thread.
                let _running = running;
                work(&stop)
            });
            while finished.recv_timeout(SIGNAL_CHECK_INTERVAL) == Err(RecvTimeoutError::Timeout) {
                if let Err(interrupt) = Python::attach(|py| py.check_signals()) {
                    stop.store(true, Ordering::Relaxed);
                    return Err(interrupt);
                }
            }
            Ok(worker
                .join()
                .unwrap_or_else(|payload| panic::resume_unwind(payload)))
        })
    })
}

#[pymodule(name = "dashing_salesman")]
mod python {
    use std::time::Duration;

    use numpy::{IntoPyArray, PyArray1, PyReadonlyArray1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;

    /// Stands in for a solve until there is one: works for `seconds`, then
    /// returns the positions of `values` from smallest to largest.
    #[pyfunction]
    fn dummy<'py>(
        py: Python<'py>,
        values: PyReadonlyArray1<'py, f64>,
        seconds: f64,
    ) -> PyResult<Bound<'py, PyArray1<i64>>> {
        let duration = Duration::try_from_secs_f64(seconds)
            .map_err(|error| PyValueError::new_err(format!("seconds is {seconds}: {error}")))?;
        let values: Vec<f64> = values.as_array().iter().copied().collect();
        let positions =
            super::interruptible(py, |stop| dashing_salesman::dummy(&values, duration, stop))?
                .expect("only Ctrl-C stops the work, and that has returned already");
        let positions: Vec<i64> = positions.into_iter().map(|p| p as i64).collect();
        Ok(positions.into_pyarray(py))
    }
}
