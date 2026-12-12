//! waysip: select an area, a point or an output on a Wayland desktop and print it, like
//! slurp.
//!
//! Exit codes: 0 selected, 1 canceled or failed, 2 bad usage.

mod app;
#[cfg(feature = "benchmark")]
mod bench;
mod boxes;
mod cli;
#[cfg(feature = "completions")]
mod completions;
mod format;
#[cfg(feature = "freeze")]
mod freeze;
#[cfg(feature = "logger")]
mod logger;
mod settings;

use std::io::IsTerminal;
use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    let settings = match settings::resolve(&cli) {
        Ok(settings) => settings,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    #[cfg(feature = "logger")]
    if matches!(settings.command, settings::Command::Select(_)) {
        logger::init(&settings);
    }
    let stdin = std::io::stdin();
    let stdin = app::Stdin {
        terminal: stdin.is_terminal(),
        reader: stdin.lock(),
    };
    let ran = app::run(
        &settings,
        stdin,
        &mut app::Wayland,
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
