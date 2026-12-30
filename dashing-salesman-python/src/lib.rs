use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use std::{panic, thread};

use dashing_salesman::{EndpointMode, Error, InitialCity, Move};
use numpy::{PyReadonlyArrayDyn, PyUntypedArrayMethods};
use pyo3::exceptions::{PyKeyboardInterrupt, PyOverflowError, PyTypeError, PyValueError};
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
    work: impl FnOnce(&AtomicBool) -> Result<T, Error> + Send,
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
            worker
                .join()
                .unwrap_or_else(|payload| panic::resume_unwind(payload))
                .map_err(to_python)
        })
    })
}

fn to_python(error: Error) -> PyErr {
    match error {
        Error::Invalid(message) => PyValueError::new_err(message),
        Error::Stopped => PyKeyboardInterrupt::new_err(()),
    }
}

/// Reads the number passed as the argument `name`. Unlike PyO3's own conversion, it raises
/// `ValueError` instead of `OverflowError` for negative or huge numbers.
fn number<'py, T>(name: &str, value: &Bound<'py, PyAny>) -> PyResult<T>
where
    T: for<'a> FromPyObject<'a, 'py, Error = PyErr>,
{
    value.extract().map_err(|error: PyErr| {
        if error.is_instance_of::<PyOverflowError>(value.py()) {
            PyValueError::new_err(format!("{name} is {value}, which is out of range"))
        } else {
            PyTypeError::new_err(format!("{name}: {}", error.value(value.py())))
        }
    })
}

/// Reads the argument `time_budget`.
fn seconds(value: &Bound<'_, PyAny>) -> PyResult<Duration> {
    let seconds: f64 = number("time_budget", value)?;
    Duration::try_from_secs_f64(seconds).map_err(|_| {
        PyValueError::new_err(format!(
            "time_budget is {seconds}, but must be a finite number of seconds from 0"
        ))
    })
}

/// Turns the argument `name` into an array of `f64` whose rows lie one after the other. It only
/// copies if the argument is not such an array already.
fn array<'py>(name: &str, value: &Bound<'py, PyAny>) -> PyResult<PyReadonlyArrayDyn<'py, f64>> {
    let py = value.py();
    let requirements = ["C_CONTIGUOUS", "ALIGNED"];
    let array = py
        .import("numpy")?
        .call_method1("require", (value, numpy::dtype::<f64>(py), requirements))
        .map_err(|error| {
            let message = format!("{name}: {}", error.value(py));
            if error.is_instance_of::<PyTypeError>(py) {
                PyTypeError::new_err(message)
            } else if error.is_instance_of::<PyValueError>(py)
                || error.is_instance_of::<PyOverflowError>(py)
            {
                PyValueError::new_err(message)
            } else {
                error
            }
        })?;
    array.extract()
}

fn wrong_shape(expected: &str, array: &PyReadonlyArrayDyn<'_, f64>) -> PyErr {
    let shape = array.shape();
    PyValueError::new_err(format!("{expected}, but the shape is {shape:?}"))
}

fn endpoint_mode(
    path: bool,
    start: Option<Bound<'_, PyAny>>,
    end: Option<Bound<'_, PyAny>>,
) -> PyResult<EndpointMode> {
    let start = start.map(|city| number("start", &city)).transpose()?;
    let end = end.map(|city| number("end", &city)).transpose()?;
    match (path, start, end) {
        (false, None, None) => Ok(EndpointMode::RoundTrip),
        (false, _, _) => Err(PyValueError::new_err(
            "start and end only work with path=True, because a round trip has no ends",
        )),
        (true, None, None) => Ok(EndpointMode::FreeEnds),
        (true, Some(start), None) => Ok(EndpointMode::FixedStart { start }),
        (true, Some(start), Some(end)) => Ok(EndpointMode::FixedStartAndEnd { start, end }),
        (true, None, Some(_)) => Err(PyValueError::new_err(
            "end does not work without start. Instead, pass the city as start and reverse the \
             order in the result. If the matrix is asymmetric, also transpose it first",
        )),
    }
}

/// Reads the argument `initial_city`: a city number, "all" or nothing.
fn initial(value: Option<Bound<'_, PyAny>>) -> PyResult<InitialCity> {
    let Some(value) = value else {
        return Ok(InitialCity::First);
    };
    match value.extract::<&str>() {
        Ok("all") => Ok(InitialCity::All),
        Ok(other) => Err(PyValueError::new_err(format!(
            "initial_city is {other:?}, but must be a city number or \"all\""
        ))),
        Err(_) => number("initial_city", &value).map(InitialCity::City),
    }
}

/// Reads the argument `order`: anything NumPy can turn into one row of whole numbers.
fn city_numbers(value: &Bound<'_, PyAny>) -> PyResult<Vec<usize>> {
    let py = value.py();
    let array = py
        .import("numpy")?
        .call_method1("asarray", (value,))
        .map_err(|error| PyValueError::new_err(format!("order: {}", error.value(py))))?;
    let shape: Vec<usize> = array.getattr("shape")?.extract()?;
    if shape.len() != 1 {
        return Err(PyValueError::new_err(format!(
            "order must be one row of city numbers, but the shape is {shape:?}"
        )));
    }
    let dtype = array.getattr("dtype")?;
    let kind: String = dtype.getattr("kind")?.extract()?;
    // NumPy makes an empty list an array of floats, and huge numbers an array of objects.
    if shape != [0] && !["i", "u", "O"].contains(&kind.as_str()) {
        return Err(PyTypeError::new_err(format!(
            "order must hold whole numbers, but holds {dtype}"
        )));
    }
    array
        .call_method0("tolist")?
        .try_iter()?
        .map(|city| number("a city in order", &city?))
        .collect()
}

fn move_rule(name: &str) -> PyResult<Move> {
    match name {
        "best" => Ok(Move::Best),
        "first" => Ok(Move::First),
        _ => Err(PyValueError::new_err(format!(
            "move is {name:?}, but must be \"best\" or \"first\""
        ))),
    }
}

#[pymodule(name = "dashing_salesman")]
mod python {
    use dashing_salesman::Metric;
    use numpy::{IntoPyArray, PyArray1, PyUntypedArrayMethods};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;

    use super::{
        array, city_numbers, endpoint_mode, initial, interruptible, move_rule, number, seconds,
        to_python, wrong_shape,
    };

    /// A set of cities, the cost of travelling between each pair, and an endpoint mode.
    ///
    /// The cities are numbered from 0. Without further arguments, the trip is a round trip. With
    /// path=True it is a path, whose ends are free unless you pass start, or start and end.
    ///
    /// Create one with from_coordinates or from_matrix. Every method that searches can be stopped
    /// with Ctrl-C from Python's main thread and then raises KeyboardInterrupt.
    ///
    /// >>> instance = Instance.from_coordinates([[0, 0], [3, 4], [0, 4], [3, 0]])
    /// >>> trip = instance.solve(time_budget=1)
    /// >>> trip.order.tolist(), trip.cost
    /// ([0, 2, 1, 3], 14.0)
    #[pyclass(frozen, module = "dashing_salesman")]
    struct Instance(dashing_salesman::Instance);

    #[pymethods]
    impl Instance {
        /// Creates an instance from an array with one row per city, holding its x and y.
        ///
        /// metric is "euclidean" (the straight-line distance), "rounded" (to the nearest whole
        /// number, EUC_2D in TSPLIB) or "rounded_up" (CEIL_2D). path, start and end set the ends of
        /// the trip, as described for the class. start and end are city numbers.
        ///
        /// Returns the instance, which keeps its own copy of the coordinates.
        ///
        /// Raises ValueError if xy does not have two columns, if there are no cities, if a
        /// coordinate is not finite or the cities are so far apart that a tour's total would
        /// overflow, if metric is unknown, or if path, start and end do not fit together or name a
        /// city that does not exist. Raises TypeError if an argument has the wrong type.
        #[staticmethod]
        #[pyo3(signature = (xy, metric="euclidean", path=false, start=None, end=None))]
        fn from_coordinates(
            xy: &Bound<'_, PyAny>,
            metric: &str,
            path: bool,
            start: Option<Bound<'_, PyAny>>,
            end: Option<Bound<'_, PyAny>>,
        ) -> PyResult<Self> {
            let metric = match metric {
                "euclidean" => Metric::Euclidean,
                "rounded" => Metric::Rounded,
                "rounded_up" => Metric::RoundedUp,
                _ => {
                    return Err(PyValueError::new_err(format!(
                        "metric is {metric:?}, but must be \"euclidean\", \"rounded\" or \
                         \"rounded_up\""
                    )));
                }
            };
            let endpoints = endpoint_mode(path, start, end)?;
            let xy = array("xy", xy)?;
            // NumPy gives an empty list the shape (0,).
            if !matches!(xy.shape(), [0] | [_, 2]) {
                return Err(wrong_shape(
                    "xy needs one row per city with its x and y",
                    &xy,
                ));
            }
            let xy = xy
                .as_slice()?
                .chunks_exact(2)
                .map(|city| [city[0], city[1]]);
            dashing_salesman::Instance::from_coordinates(xy.collect(), metric, endpoints)
                .map(Self)
                .map_err(to_python)
        }

        /// Creates an instance from a square matrix, where costs[a, b] is the cost of travelling
        /// from city a to city b. The diagonal is never read.
        ///
        /// For a missing connection, enter a large finite cost. path, start and end set the ends of
        /// the trip, as described for the class. start and end are city numbers.
        ///
        /// Returns the instance, which keeps its own copy of the matrix.
        ///
        /// Raises ValueError if costs is not square, if there are no cities, if a cost is NaN,
        /// infinite, negative or so large that a tour's total would overflow, or if path, start and
        /// end do not fit together or name a city that does not exist. Raises TypeError if an
        /// argument has the wrong type.
        #[staticmethod]
        #[pyo3(signature = (costs, path=false, start=None, end=None))]
        fn from_matrix(
            costs: &Bound<'_, PyAny>,
            path: bool,
            start: Option<Bound<'_, PyAny>>,
            end: Option<Bound<'_, PyAny>>,
        ) -> PyResult<Self> {
            let endpoints = endpoint_mode(path, start, end)?;
            let costs = array("costs", costs)?;
            if !matches!(costs.shape(), [0]) && !matches!(costs.shape(), [a, b] if a == b) {
                return Err(wrong_shape("costs must be a square matrix", &costs));
            }
            dashing_salesman::Instance::from_matrix(costs.as_slice()?.to_vec(), endpoints)
                .map(Self)
                .map_err(to_python)
        }

        /// Whether travelling from A to B always costs the same as from B to A, apart from a
        /// relative 1e-12.
        #[getter]
        fn symmetric(&self) -> bool {
            self.0.symmetric()
        }

        /// Finds a very good tour or path within time_budget seconds. With up to 14 cities it
        /// returns at once, otherwise it uses all the time. If that is too short to build any
        /// tour, it takes longer.
        ///
        /// threads is the number of threads to use, by default one per physical core. There are
        /// never more than logical cores, or than one per 1,000 cities for at least 10,000 cities
        /// given as coordinates. Pass 1 if you run several searches at the same time.
        ///
        /// With enough time, all threads combine many tours together instead of each improving a
        /// single one: at least 3 ms per city for up to 10,000 cities given as coordinates, the same
        /// for up to 1,500 cities given as a symmetric matrix, and 5 ms for up to 1,500 with an
        /// asymmetric one. With coordinates and more than one thread, this goes up to 31,623 cities,
        /// and for up to 10,000 cities it begins at 0.4 ms per city: one thread improves a single tour
        /// then, and the others combine.
        ///
        /// The same seed need not give the same result twice, because the search depends on the
        /// clock. seed is a whole number from 0.
        ///
        /// Returns a Trip.
        ///
        /// Raises ValueError if time_budget is negative or not finite, if seed or threads is out
        /// of range, or if threads is 0. Raises TypeError if an argument has the wrong type, and
        /// KeyboardInterrupt on Ctrl-C.
        #[pyo3(signature = (time_budget, seed=None, threads=None), text_signature = "($self, time_budget, seed=0, threads=None)")]
        fn solve(
            &self,
            py: Python<'_>,
            time_budget: &Bound<'_, PyAny>,
            seed: Option<Bound<'_, PyAny>>,
            threads: Option<Bound<'_, PyAny>>,
        ) -> PyResult<Trip> {
            let time_budget = seconds(time_budget)?;
            let seed = seed.map_or(Ok(0), |seed| number("seed", &seed))?;
            let threads = threads
                .map(|threads| number("threads", &threads))
                .transpose()?;
            let trip = interruptible(py, |stop| self.0.solve(time_budget, seed, threads, stop))?;
            Ok(Trip::new(py, trip))
        }

        /// Looks for an optimal tour or path and a proof that no cheaper one exists. If time_budget, in
        /// seconds, runs out before that, it returns the best one so far, a lower bound and the gap
        /// between them. If the time is too short to build any tour and to compare all pairs of
        /// cities once, it takes longer.
        ///
        /// Without a time_budget, it runs until there is a proof. Only if so many edges could be part
        /// of a better tour that a proof is out of reach, it stops early. That is typical for
        /// instances with more than about 1,000 cities.
        ///
        /// Returns an ExactTrip.
        ///
        /// Raises ValueError if time_budget is negative or not finite, TypeError if it is not a
        /// number, and KeyboardInterrupt on Ctrl-C.
        #[pyo3(signature = (time_budget=None))]
        fn solve_exact(
            &self,
            py: Python<'_>,
            time_budget: Option<Bound<'_, PyAny>>,
        ) -> PyResult<ExactTrip> {
            let time_budget = time_budget.map(|budget| seconds(&budget)).transpose()?;
            let trip = interruptible(py, |stop| self.0.solve_exact(time_budget, stop))?;
            Ok(ExactTrip {
                order: city_array(py, trip.order),
                cost: trip.cost,
                lower_bound: trip.lower_bound,
                gap_percent: trip.gap_percent,
                proven_optimal: trip.proven_optimal,
            })
        }

        /// Calculates a cost that no tour or path of this instance can beat. The same instance always
        /// gives the same result.
        ///
        /// It takes about 6 seconds per 100,000 cities given as coordinates, and about 90 seconds
        /// and 0.5 GB of memory for 1 million. It can take longer if they lie in clusters far
        /// apart. For a matrix, the time grows with the square of the number of cities, and
        /// asymmetric instances take longer. Even an optimal tour is typically 0.5 to 0.9% above the
        /// lower bound, on some instances more. If the cities lie along a line or in a long, narrow
        /// strip, the bound can be as low as half the optimum. With a matrix, it can be far too low if a
        /// few cities are much cheaper to reach than all others.
        ///
        /// At 10,000 cities, a symmetric matrix takes a few seconds on a laptop, and an asymmetric one up
        /// to about 36.
        ///
        /// Returns the bound. Raises KeyboardInterrupt on Ctrl-C.
        fn lower_bound(&self, py: Python<'_>) -> PyResult<f64> {
            interruptible(py, |stop| self.0.lower_bound(stop))
        }

        /// Builds a tour or path by going to the nearest unvisited city. A fixed end comes last.
        ///
        /// initial_city is where building begins: by default city 0 or the fixed start. "all"
        /// tries every city and keeps the best. It cannot be passed when the start is fixed.
        ///
        /// Returns a Trip.
        ///
        /// Raises ValueError if initial_city is not a city or "all", or is passed with a fixed
        /// start, TypeError if it has the wrong type, and KeyboardInterrupt on Ctrl-C.
        #[pyo3(signature = (initial_city=None))]
        fn nearest_city(
            &self,
            py: Python<'_>,
            initial_city: Option<Bound<'_, PyAny>>,
        ) -> PyResult<Trip> {
            let initial_city = initial(initial_city)?;
            let trip = interruptible(py, |stop| self.0.nearest_city(initial_city, stop))?;
            Ok(Trip::new(py, trip))
        }

        /// Builds a tour or path by repeatedly inserting the city that makes it grow least, at
        /// the position where it does so. Some call this greedy insertion.
        ///
        /// initial_city works as for nearest_city.
        ///
        /// Returns a Trip. Raises the same errors as nearest_city.
        #[pyo3(signature = (initial_city=None))]
        fn cheapest_insertion(
            &self,
            py: Python<'_>,
            initial_city: Option<Bound<'_, PyAny>>,
        ) -> PyResult<Trip> {
            let initial_city = initial(initial_city)?;
            let trip = interruptible(py, |stop| self.0.cheapest_insertion(initial_city, stop))?;
            Ok(Trip::new(py, trip))
        }

        /// Builds a tour or path by repeatedly inserting the city with the largest regret for k:
        /// how much more its k-th best position costs than its best one.
        ///
        /// Equal regrets go to the city that is cheapest to insert, then to the lowest number.
        /// While there are fewer than k positions, it takes the cheapest insertion.
        /// initial_city works as for nearest_city. k is at least 2.
        ///
        /// Returns a Trip. Raises ValueError if k is below 2 or out of range, TypeError if it is
        /// not a whole number, and otherwise the same errors as nearest_city.
        #[pyo3(signature = (k=None, initial_city=None), text_signature = "($self, k=2, initial_city=None)")]
        fn regret_insertion(
            &self,
            py: Python<'_>,
            k: Option<Bound<'_, PyAny>>,
            initial_city: Option<Bound<'_, PyAny>>,
        ) -> PyResult<Trip> {
            let k = k.map_or(Ok(2), |k| number("k", &k))?;
            let initial_city = initial(initial_city)?;
            let trip = interruptible(py, |stop| self.0.regret_insertion(k, initial_city, stop))?;
            Ok(Trip::new(py, trip))
        }

        /// Exchanges two cities of order until no exchange helps, and returns the result.
        ///
        /// move is "best" (the best exchange per step) or "first" (the first improving one).
        /// Fixed ends never move. order holds every city exactly once and fits the fixed ends.
        ///
        /// Returns a Trip.
        ///
        /// Raises ValueError if order does not fit the instance or move is unknown, TypeError if
        /// order does not hold whole numbers, and KeyboardInterrupt on Ctrl-C.
        #[pyo3(signature = (order, r#move="best"))]
        fn swap(&self, py: Python<'_>, order: &Bound<'_, PyAny>, r#move: &str) -> PyResult<Trip> {
            let (order, rule) = (city_numbers(order)?, move_rule(r#move)?);
            let trip = interruptible(py, |stop| self.0.swap(&order, rule, stop))?;
            Ok(Trip::new(py, trip))
        }

        /// Reverses a stretch of order until no reversal helps (2-opt), and returns the result.
        ///
        /// move is "best" (the best reversal per step) or "first" (the first improving one).
        /// Fixed ends never move. order holds every city exactly once and fits the fixed ends.
        ///
        /// Returns a Trip.
        ///
        /// Raises ValueError if order does not fit the instance or move is unknown, TypeError if
        /// order does not hold whole numbers, and KeyboardInterrupt on Ctrl-C.
        #[pyo3(signature = (order, r#move="best"))]
        fn two_opt(
            &self,
            py: Python<'_>,
            order: &Bound<'_, PyAny>,
            r#move: &str,
        ) -> PyResult<Trip> {
            let (order, rule) = (city_numbers(order)?, move_rule(r#move)?);
            let trip = interruptible(py, |stop| self.0.two_opt(&order, rule, stop))?;
            Ok(Trip::new(py, trip))
        }

        /// Builds a tour or path by always taking the cheapest edge that still fits, until all
        /// cities are joined. If several edges cost the same, it may take any of them first.
        ///
        /// Returns a Trip. Raises KeyboardInterrupt on Ctrl-C.
        fn greedy_edge_matching(&self, py: Python<'_>) -> PyResult<Trip> {
            let trip = interruptible(py, |stop| self.0.greedy_edge_matching(stop))?;
            Ok(Trip::new(py, trip))
        }
    }

    /// A tour or path through all cities, and what it costs.
    #[pyclass(frozen, module = "dashing_salesman")]
    struct Trip {
        /// The cities as they are visited, without the first city repeated at the end.
        #[pyo3(get)]
        order: Py<PyArray1<i64>>,
        /// The sum of the costs along order, including the way back in a round trip.
        #[pyo3(get)]
        cost: f64,
    }

    impl Trip {
        fn new(py: Python<'_>, trip: dashing_salesman::Trip) -> Self {
            Self {
                order: city_array(py, trip.order),
                cost: trip.cost,
            }
        }
    }

    /// The best tour or path that an exact solve found, and what it could prove about it.
    #[pyclass(frozen, module = "dashing_salesman")]
    struct ExactTrip {
        /// The cities as they are visited, without the first city repeated at the end.
        #[pyo3(get)]
        order: Py<PyArray1<i64>>,
        /// The sum of the costs along order, including the way back in a round trip.
        #[pyo3(get)]
        cost: f64,
        /// A cost that no tour or path of the instance can beat.
        #[pyo3(get)]
        lower_bound: f64,
        /// How far cost is above lower_bound, as a percentage of lower_bound. Infinite if only
        /// lower_bound is 0.
        #[pyo3(get)]
        gap_percent: f64,
        /// Whether it is proven that no cheaper one exists. With fractional costs, or if a tour costs
        /// 2**53 or more, it means that none is cheaper by more than one billionth of cost.
        #[pyo3(get)]
        proven_optimal: bool,
    }

    fn city_array(py: Python<'_>, order: Vec<usize>) -> Py<PyArray1<i64>> {
        let order: Vec<i64> = order.into_iter().map(|city| city as i64).collect();
        order.into_pyarray(py).unbind()
    }
}
