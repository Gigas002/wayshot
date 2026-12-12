//! The command line.

use std::ffi::OsString;

use clap::Parser;

#[cfg(test)]
mod tests;

/// Freeze the screen of a Wayland desktop while a command runs.
///
/// Every output shows a capture of itself until COMMAND exits. Without a command,
/// wayfreeze prints `ready` once frozen and stays frozen until it is killed or its stdin
/// closes. Example: `wayfreeze -- sh -c 'wayshot -G "$(waysip)"'`.
#[derive(Debug, Parser)]
#[command(version, about, long_about, verbatim_doc_comment)]
pub(crate) struct Cli {
    /// The command to run while frozen, after `--`, with its arguments.
    #[arg(last = true, value_name = "COMMAND")]
    pub(crate) command: Vec<OsString>,
}
