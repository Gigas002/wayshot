//! wayfreeze: freeze the screen of a Wayland desktop while a command runs.
//!
//! Exit codes: the command's (128 + signal); 0 unfrozen without one; 1 failed; 2 bad usage.

mod cli;
mod run;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    match run::run(
        &cli,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
    ) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
