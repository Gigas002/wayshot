//! Logging to stderr with `tracing-subscriber`, at the resolved level.

use std::io;

use crate::settings::Settings;

/// Installs the subscriber, writing to stderr at `settings`' level (`INFO` by default).
pub(crate) fn init(settings: &Settings) {
    tracing_subscriber::fmt()
        .with_max_level(settings.log_level)
        .with_writer(io::stderr)
        .init();
}
