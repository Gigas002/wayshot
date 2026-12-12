//! waypicker: print the color of a pixel on a Wayland desktop.
//!
//! Exit codes: 0 printed, 1 the capture failed, 2 bad usage.

mod app;
mod cli;
mod error;

use std::io::IsTerminal;
use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    let stdin = std::io::stdin();
    let stdin = app::Stdin {
        terminal: stdin.is_terminal(),
        reader: stdin.lock(),
    };
    let ran = app::run(
        &cli,
        stdin,
        waypicker_app::WaylandSource::connect,
        &mut std::io::stdout().lock(),
    );
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(e.exit_code())
        }
    }
}
