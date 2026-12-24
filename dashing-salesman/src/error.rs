use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

/// Why there is no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The input is wrong. The message names the exact problem.
    Invalid(String),
    /// The stop flag was set.
    Stopped,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message),
            Self::Stopped => f.write_str("stopped before there was a result"),
        }
    }
}

impl std::error::Error for Error {}

/// Ends the calling method through `?` once `stop` is set. Long loops call this often enough for
/// Ctrl-C to feel immediate.
pub(crate) fn check_stop(stop: &AtomicBool) -> Result<(), Error> {
    if stop.load(Ordering::Relaxed) {
        return Err(Error::Stopped);
    }
    Ok(())
}
