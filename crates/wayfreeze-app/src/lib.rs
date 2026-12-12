//! wayfreeze's use case: freeze every output with its own capture, run a command, unfreeze.

mod error;
mod frozen;

pub use error::Error;
pub use frozen::{Frozen, run_frozen};
