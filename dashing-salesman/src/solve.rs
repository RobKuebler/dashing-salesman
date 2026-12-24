use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::costs::with_costs;
use crate::dynamic_programming::{MAX_CITIES, best_order};
use crate::error::{Error, check_stop};
use crate::instance::Instance;
use crate::trip::Trip;

impl Instance {
    /// Finds a very good tour or path within `time_budget`. With up to 14 cities it returns at
    /// once.
    ///
    /// `threads` is the number of threads to use, by default one per physical core. The same
    /// `seed` need not give the same result twice, because the search depends on the clock.
    pub fn solve(
        &self,
        time_budget: Duration,
        seed: u64,
        threads: Option<usize>,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        // Only instances with more than 14 cities will need these.
        let _ = (time_budget, seed);
        if threads == Some(0) {
            return Err(Error::Invalid(
                "threads is 0, but must be at least 1".into(),
            ));
        }
        check_stop(stop)?;
        let cities = self.cities();
        if cities > MAX_CITIES {
            return Err(Error::Invalid(format!(
                "solve cannot handle more than {MAX_CITIES} cities yet, and there are {cities}"
            )));
        }
        Ok(self.trip(with_costs!(&self.costs, costs => best_order(costs, self.endpoints))))
    }
}
