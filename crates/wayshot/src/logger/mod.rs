//! Stderr logging via `tracing-subscriber`, configured exclusively from [`Settings`].

use std::io;

use crate::settings::Settings;

#[cfg(test)]
mod tests;

/// Initializes the global `tracing` subscriber writing formatted logs to stderr.
pub(crate) fn init(settings: &Settings) {
    tracing_subscriber::fmt()
        .with_max_level(settings.log_level)
        .with_writer(io::stderr)
        .init();
}
