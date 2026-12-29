use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::error::{Error, check_stop};

/// How many calls of [`Watch::time_is_up`] go by between two looks at the clock and the stop flag.
/// One look takes about as long as calculating a few costs.
const CALLS_PER_LOOK: u32 = 16;

/// When a search ends.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Limit {
    /// This long after the call began, or after the trial did if a search only gets a try.
    Time { began: Instant, budget: Duration },
    /// After this many kicks. Everything that otherwise goes by the clock then goes by the kicks,
    /// so the same seed gives the same result. For tests and benchmarks only.
    #[cfg_attr(not(test), allow(dead_code))]
    Kicks(u64),
}

impl Limit {
    /// The same limit for a search that begins now.
    pub(crate) fn starting_now(self) -> Self {
        match self {
            Self::Time { budget, .. } => Self::Time {
                began: Instant::now(),
                budget,
            },
            Self::Kicks(_) => self,
        }
    }
}

/// Prototype of ticket 09, to be removed before anything is merged: what paths and matrices do not use yet, and two
/// options for every crossover. The search reads it from the watch only because the watch gets everywhere.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tricks {
    /// With at least this much time per city, paths and matrices combine tours too.
    pub(crate) combine_from: Option<Duration>,
    /// Matrices get route kicks, as coordinates do.
    pub(crate) route_kicks: bool,
    /// Half of the kicks on matrices begin at the worst placed of a few cities, as for coordinates.
    pub(crate) aimed_kicks: bool,
    /// Matrices get renumbered along a first tour, as coordinates do along a Hilbert curve.
    pub(crate) renumber: bool,
    /// The crossover takes this many times as many tours.
    pub(crate) more_tours: Option<f64>,
    /// Prints how the crossover gets on.
    pub(crate) log: bool,
}

impl Tricks {
    pub(crate) fn from_env() -> Self {
        let number = |name| -> Option<f64> {
            let text = std::env::var(name).ok()?;
            Some(
                text.parse()
                    .unwrap_or_else(|_| panic!("{name} is {text:?}")),
            )
        };
        Self {
            combine_from: number("TSP_COMBINE_MS").map(|ms| Duration::from_secs_f64(ms / 1e3)),
            route_kicks: number("TSP_ROUTE").is_some(),
            aimed_kicks: number("TSP_AIM").is_some(),
            renumber: number("TSP_RENUMBER").is_some(),
            more_tours: number("TSP_TOURS"),
            log: number("TSP_LOG").is_some(),
        }
    }
}

/// Keeps an eye on the time budget and the stop flag.
pub(crate) struct Watch<'a> {
    pub(crate) tricks: Tricks,
    /// Whether the search combined tours. Only tests ask.
    pub(crate) combined: bool,
    pub(crate) limit: Limit,
    pub(crate) stop: &'a AtomicBool,
    calls: u32,
    /// The time since the call began, at the last look at the clock.
    pub(crate) elapsed: Duration,
}

impl<'a> Watch<'a> {
    pub(crate) fn new(limit: Limit, stop: &'a AtomicBool) -> Self {
        Self {
            tricks: Tricks::default(),
            combined: false,
            limit,
            stop,
            calls: 0,
            elapsed: Duration::ZERO,
        }
    }

    /// Whether the time budget is used up. Meant for every step of a long loop, because it rarely
    /// looks at the clock.
    #[inline]
    pub(crate) fn time_is_up(&mut self) -> Result<bool, Error> {
        if self.calls % CALLS_PER_LOOK == 0 {
            self.look()?;
        }
        self.calls = self.calls.wrapping_add(1);
        Ok(match self.limit {
            Limit::Time { budget, .. } => self.elapsed >= budget,
            Limit::Kicks(_) => false,
        })
    }

    /// The same after a look at the clock. Meant for loops with few long steps.
    pub(crate) fn time_is_up_now(&mut self) -> Result<bool, Error> {
        self.look()?;
        self.time_is_up()
    }

    /// Looks at the clock and the stop flag at once. Meant for loops with few long steps.
    pub(crate) fn look(&mut self) -> Result<(), Error> {
        check_stop(self.stop)?;
        if let Limit::Time { began, .. } = self.limit {
            self.elapsed = began.elapsed();
        }
        Ok(())
    }

    /// A tenth of the time that is left, or of the kicks. Two searches that get this much each are
    /// taken off the kicks of this watch. Call [`starting_now`](Limit::starting_now) when each begins.
    pub(crate) fn tenth_for_two(&mut self) -> Result<Limit, Error> {
        self.look()?;
        Ok(match &mut self.limit {
            Limit::Time { began, budget } => Limit::Time {
                began: *began,
                budget: budget.saturating_sub(self.elapsed) / 10,
            },
            Limit::Kicks(kicks) => {
                let tenth = *kicks / 10;
                *kicks -= 2 * tenth;
                Limit::Kicks(tenth)
            }
        })
    }

    /// The time since the call began, or always 0 if the number of kicks is fixed.
    pub(crate) fn now(&self) -> Duration {
        match self.limit {
            Limit::Time { began, .. } => began.elapsed(),
            Limit::Kicks(_) => Duration::ZERO,
        }
    }

    /// The share of the kicks that is still to come, from 1 down to 0. `began` is when the first
    /// one began, and `kicks` is how many there were.
    pub(crate) fn share_left(&self, began: Duration, kicks: u64) -> f64 {
        match self.limit {
            Limit::Time { budget, .. } if self.elapsed < budget => {
                (budget - self.elapsed).div_duration_f64(budget - began)
            }
            Limit::Kicks(limit) if kicks < limit => (limit - kicks) as f64 / limit as f64,
            _ => 0.0,
        }
    }
}
